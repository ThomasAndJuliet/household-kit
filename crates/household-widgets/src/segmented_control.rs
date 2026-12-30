// SPDX-License-Identifier: GPL-3.0-only

//! A choice of a few, all of them shown: joined parts in one bar, of which one
//! is chosen.
//!
//! The bar is a toggle, so it is a toggle high ([`toggle_height`]: 26 at
//! the default interface size), not a button's height. Its [`OUTLINE`] is
//! drawn by the bar inside its own edge
//! and takes no layout room (household padding system: "the iced approach
//! of considering the border as drawn inside the box"): the parts stand one
//! outline's width inside the bar, so a chosen end part's fill
//! meets the outline and the outline never covers a part's fill or its
//! keyboard focus, which is drawn on the part's own edge.
//!
//! # What it is made of
//!
//! **Each part is a [`Pressable`]**, as every button of the kit is, so what a
//! press is, by a pointer, a key or assistive technology, is said there and not
//! here. A part's look is a function of its state and the theme ([`paint`]):
//! the chosen part is the muted accent, and the pointer lays a wash over what a
//! part shows at rest. What stands on it, an icon and the label, is a
//! [`Face`].
//!
//! **What holds the parts** ([`Bar`]) gives them their places, and draws what
//! is the bar's and no part's: the ground under them, the lines between two
//! that are not chosen, the pale wash on one that cannot be had, and the
//! outline round them all.
//!
//! # Widths
//!
//! All parts are as wide as each other: as the widest label needs in the wider
//! of its two styles, so choosing one moves nothing; or as wide as the
//! caller says, for bars that are to line up. In less room than that
//! each has its share. Then the icons go first, all of them together, as soon as
//! the widest label would be cut beside one, and after that a label ends in an
//! ellipsis.
//!
//! The words are in the styles of the type module ([`LABEL`], [`CHOSEN`]). The
//! styles are asked whenever the bar is laid out, and what is kept of a label is
//! its text as it was set then ([`OneLine`]), which the next layout compares with
//! the style as it is by that time. So a bar that stands while the size of the
//! text changes needs to be told nothing. One number is not the bar's own: a
//! `part_width` its caller gave stays what it was until the caller gives
//! another. A caller that measured it ([`preferred_part_width`]) measures it
//! again.
//!
//! # The keyboard
//!
//! The bar is **one stop** of Tab: the chosen part, or the first where none is
//! chosen. From there the arrows go to the parts beside it, and Home and End to
//! the ends ([`Axis::direction`]). Going to a part does not
//! choose it, since a choice can have consequences: Space or Enter does.
//!
//! A part that cannot be had is reached like any other, because its tip says
//! why. The arrows tell the window which part the keyboard is at
//! ([`crate::window::keyboard_target`]), so the tip comes after the usual delay,
//! and at once on Alt+H.
//!
//! The focus itself is the part's ([`crate::press`]). The bar keeps no copy of
//! it: it asks the parts which of them has it.
//!
//! # Assistive technology
//!
//! It is a group of radio buttons. Each part says its label, whether it is the
//! chosen one, and why it cannot be had where it cannot. The group has the name
//! of what the bar stands in, a setting's title
//! ([`called`](crate::view::IntoPart::called)).

use std::rc::Rc;

use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Border, Color, Event, Length, Padding, Point, Rectangle, Size, Vector};
use cosmic::widget::icon::Icon;
use cosmic::{Element, Renderer, Theme, widget};

use crate::button::{fade, part_corners};
use crate::focus::{FocusProbe, Wanted};
use crate::frames::{self, Kind};
use crate::hover_card;
use crate::list_navigation::Axis;
use crate::muted_colours;
use crate::pressable::{Ink, Paint, Pressable, Said, Standing, State, keep_the_place};
use crate::spacing::{SPACE_S, SPACE_XXS, toggle_height};
use crate::text_style::{OneLine, TextStyle};

/// A part's label
const LABEL: TextStyle = TextStyle::Interface;
/// The chosen part's label
const CHOSEN: TextStyle = TextStyle::InterfaceEmphasised;
/// The stroke round the bar, inside its edge: a line, not a layout size
pub const OUTLINE: f32 = 1.0;

/// One choice in a bar. A missing message disables activation.
pub struct Choice<M> {
    pub label: String,
    pub icon: Option<Icon>,
    pub message: Option<M>,
    pub tip: Option<String>,
}

/// A single-selection control. Supply the same `part_width` and `reserve_icon`
/// to align the segment edges and labels of neighbouring bars. With no width
/// supplied, the widest choice sets the preferred width of each segment.
/// A `selected` that is none of the choices is as none.
pub fn view<'a, M: Clone + 'static>(
    choices: Vec<Choice<M>>,
    selected: Option<usize>,
    part_width: Option<f32>,
    reserve_icon: bool,
) -> Element<'a, M> {
    view_beside(choices, selected, part_width, reserve_icon, None, None)
}

/// [`view`], where the bar as a whole is `called` something to assistive
/// technology, by the words that stand beside it on the screen, and is told the
/// `reason` that none of its choices can be had. Nothing is drawn of either
pub(crate) fn view_beside<'a, M: Clone + 'static>(
    choices: Vec<Choice<M>>,
    selected: Option<usize>,
    part_width: Option<f32>,
    reserve_icon: bool,
    called: Option<Rc<str>>,
    reason: Option<String>,
) -> Element<'a, M> {
    if choices.is_empty() {
        return widget::Space::new().width(0).height(toggle_height()).into();
    }
    let mut bar = Bar::new(choices, selected, part_width, reserve_icon);
    bar.called = called;
    bar.reason = reason;
    Element::new(bar)
}

/// The room a label takes whether its part is chosen or not
fn label_width(text: &str) -> f32 {
    LABEL.width_of(text).max(CHOSEN.width_of(text))
}

/// The room an icon takes before a label: the icon and its gap
fn icon_slot() -> f32 {
    f32::from(LABEL.letter_sized()) + SPACE_XXS
}

/// Width for a full label in either style, including the theme's insets
/// and, when reserved, the icon and gap: a whole number of pixels, rounded
/// up, so that a part given exactly this loses nothing of its label to a
/// fraction when its insets are taken off again.
pub fn preferred_part_width(label: &str, has_icon_slot: bool) -> f32 {
    let icon_slot = if has_icon_slot { icon_slot() } else { 0.0 };
    (2.0 * SPACE_S + icon_slot + label_width(label)).ceil()
}

/// The labels of a bar, which its parts share, since all of them together
/// decide how wide each is and whether any shows its icon
struct Labels {
    all: Vec<String>,
    /// Some part has an icon, or room for one is kept in every part
    with_icons: bool,
}

impl Labels {
    /// What a part needs to show the widest label whole, and its icon with it,
    /// as text is set now
    fn widest_part(&self) -> f32 {
        self.all
            .iter()
            .map(|label| preferred_part_width(label, self.with_icons))
            .fold(0.0, f32::max)
    }
}

/// What the parts stand on
fn ground(theme: &Theme) -> Color {
    theme.current_container().component.base.into()
}

/// How part `n` of `count` looks in `state`. A part that cannot be had is pale:
/// the bar lays a wash of its ground over it, and since a layer draws its boxes
/// under its words, the wash does not reach the label and the icon. They are
/// mixed toward the ground here, as much as the wash would
fn paint(n: usize, count: usize, chosen: bool, state: State, theme: &Theme) -> Paint {
    let cosmic = theme.cosmic();
    let wash = match state {
        State::Rest | State::Disabled => None,
        State::Hovered => Some(cosmic.icon_button.hover.into()),
        State::Pressed => Some(cosmic.icon_button.pressed.into()),
    };
    let (fill, on) = if chosen {
        let (fill, on) = muted_colours(theme);
        (Some(fill), on)
    } else {
        (None, theme.current_container().component.on.into())
    };
    let on = match state {
        State::Disabled => fade(on, ground(theme)),
        State::Rest | State::Hovered | State::Pressed => on,
    };
    Paint {
        background: fill,
        overlay: wash,
        text: Ink::Colour(on),
        icon: Ink::Colour(on),
        border: None,
        corners: part_corners(n, count, cosmic.corner_radii.radius_xl),
    }
}

/// What stands on a part, in all of its box: the label, and an icon before it
/// where every label fits beside one. The label is a [`OneLine`] in the face's
/// state
struct Face {
    label: String,
    style: TextStyle,
    icon: Option<Icon>,
    /// The label stands clear of an icon's place though it has no icon
    keeps_slot: bool,
    labels: Rc<Labels>,
}

impl Face {
    /// Where the icon stands in a part whose box is `bounds`, if it shows one,
    /// and the room the label has
    fn places(&self, bounds: Rectangle) -> (Option<Rectangle>, Rectangle) {
        // Whole pixels, and no more than there is
        let inset = SPACE_S.min((bounds.width / 2.0).floor());
        let start = bounds.x + inset;
        let fits = self.labels.with_icons && bounds.width >= self.labels.widest_part();
        let side = f32::from(LABEL.letter_sized());
        let icon = (fits && self.icon.is_some()).then(|| {
            let at = Point::new(start, bounds.center_y() - side / 2.0);
            Rectangle::new(at, Size::new(side, side))
        });
        let slot = if fits && (self.icon.is_some() || self.keeps_slot) {
            icon_slot()
        } else {
            0.0
        };
        let line = self.style.line();
        let label = Rectangle {
            x: start + slot,
            y: bounds.center_y() - line / 2.0,
            width: (bounds.width - 2.0 * inset - slot).max(0.0),
            height: line,
        };
        (icon, label)
    }
}

impl<M: 'static> Widget<M, Theme, Renderer> for Face {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<OneLine>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(OneLine::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let size = limits.max();
        let (_, room) = self.places(Rectangle::with_size(size));
        let words = tree.state.downcast_mut::<OneLine>();
        words.set(self.style, &self.label, room.width);
        layout::Node::new(size)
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
        let (icon_place, room) = self.places(layout.bounds());
        if let (Some(icon), Some(place)) = (&self.icon, icon_place) {
            let node = layout::Node::new(place.size()).move_to(place.position());
            let icon: Element<'_, M> = icon.clone().size(LABEL.letter_sized()).into();
            icon.as_widget().draw(
                &Tree::empty(),
                renderer,
                theme,
                style,
                Layout::new(&node),
                cursor,
                viewport,
            );
        }
        if let Some(visible) = room.intersection(viewport) {
            let words = tree.state.downcast_ref::<OneLine>();
            words.draw(renderer, room.position(), style.text_color, visible);
        }
    }
}

/// What holds the parts (see the module's documentation)
struct Bar<'a, M> {
    /// What assistive technology knows the group by
    id: Id,
    /// The group's name, where it has one
    called: Option<Rc<str>>,
    /// Why none of the choices can be had, where that is one reason
    reason: Option<String>,
    /// Each is a [`Pressable`] with its tip, which reaches out over the bar's
    /// outline, so that the parts' tips tile the whole bar
    parts: Vec<Element<'a, M>>,
    /// Whether each can be had
    enabled: Vec<bool>,
    chosen: Option<usize>,
    labels: Rc<Labels>,
    /// The width of a part its caller gave, for bars that are to match
    given_part_width: Option<f32>,
}

impl<'a, M: Clone + 'static> Bar<'a, M> {
    fn new(
        choices: Vec<Choice<M>>,
        selected: Option<usize>,
        part_width: Option<f32>,
        reserve_icon: bool,
    ) -> Self {
        let count = choices.len();
        let chosen = selected.filter(|&selected| selected < count);
        let labels = Rc::new(Labels {
            all: choices.iter().map(|choice| choice.label.clone()).collect(),
            with_icons: reserve_icon || choices.iter().any(|choice| choice.icon.is_some()),
        });
        let enabled = (choices.iter().map(|choice| choice.message.is_some())).collect();
        let part = |(n, choice): (usize, Choice<M>)| {
            let is_chosen = chosen == Some(n);
            let face = Face {
                label: choice.label.clone(),
                style: if is_chosen { CHOSEN } else { LABEL },
                icon: choice.icon,
                keeps_slot: reserve_icon,
                labels: labels.clone(),
            };
            let look = move |state, theme: &Theme| paint(n, count, is_chosen, state, theme);
            let part = Pressable::new(Element::new(face), look)
                .width(Length::Fill)
                .height(Length::Fill)
                .on_press_maybe(choice.message)
                .always_a_stop()
                .said(Said {
                    name: Some(choice.label),
                    standing: Standing::OneOf(is_chosen),
                    reason: choice.tip.clone(),
                });
            // Inside the bar's outline, which is at its ends, above and below
            let at_end = |is_end: bool| if is_end { OUTLINE } else { 0.0 };
            let inside = widget::container(part)
                .padding(Padding {
                    top: OUTLINE,
                    right: at_end(n + 1 == count),
                    bottom: OUTLINE,
                    left: at_end(n == 0),
                })
                .width(Length::Fill)
                .height(Length::Fill);
            hover_card::tip(inside.into(), choice.tip.as_deref())
        };
        Self {
            id: Id::unique(),
            called: None,
            reason: None,
            parts: choices.into_iter().enumerate().map(part).collect(),
            enabled,
            chosen,
            labels,
            given_part_width: part_width.filter(|width| width.is_finite() && *width >= 0.0),
        }
    }

    /// Hands `operation` to part `n`, or to every part
    fn operate_on(
        &mut self,
        n: Option<usize>,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let parts = self.parts.iter_mut().zip(&mut tree.children);
        for (at, ((part, state), place)) in parts.zip(layout.children()).enumerate() {
            if n.is_none_or(|n| n == at) {
                (part.as_widget_mut()).operate(state, place, renderer, operation);
            }
        }
    }

    /// Each part's own identity, and which part has the keyboard's focus
    fn stops(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> (Vec<Id>, Option<usize>) {
        let mut probe = FocusProbe::default();
        self.operate_on(None, tree, layout, renderer, &mut probe);
        let focused = probe.focused.as_ref();
        let at = focused.and_then(|focused| probe.ids.iter().position(|id| id == focused));
        (probe.ids, at)
    }
}

impl<M: Clone + 'static> Widget<M, Theme, Renderer> for Bar<'_, M> {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        keep_the_place(&mut tree.children, self.parts.len());
        tree.diff_children(&mut self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(toggle_height()))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let count = self.parts.len();
        let wanted = (self.given_part_width).unwrap_or_else(|| self.labels.widest_part());
        // What the bar prefers is its parts and the outline at both ends:
        // the parts stand inside the outline, so a bar that preferred the
        // parts alone would give each a little less than its label needs
        let preferred = Size::new(
            (wanted * count as f32 + 2.0 * OUTLINE).min(f32::MAX),
            toggle_height(),
        );
        let size = limits.resolve(Length::Shrink, self.size().height, preferred);
        let part_width = (size.width - 2.0 * OUTLINE).max(0.0) / count as f32;
        // Where part `n` begins, and the one before it ends. The first and the
        // last reach out over the outline to the bar's edge
        let edge = |n: usize| match n {
            0 => 0.0,
            n if n == count => size.width,
            n => (OUTLINE + part_width * n as f32).min(size.width),
        };
        let parts = self.parts.iter_mut().zip(&mut tree.children).enumerate();
        let places = parts.map(|(n, (part, state))| {
            let (start, end) = (edge(n), edge(n + 1));
            let room = Size::new((end - start).max(0.0), size.height);
            let limits = layout::Limits::new(room, room);
            (part.as_widget_mut())
                .layout(state, renderer, &limits)
                .move_to(Point::new(start, 0.0))
        });
        let places = places.collect();
        layout::Node::with_children(size, places)
    }

    /// The bar is one stop: the part that has the focus, or else the chosen
    /// one, or else the first. So an operation is handed that part alone, but
    /// for one that gives the focus to a part by its name ([`Wanted`]), which
    /// is handed them all
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut wanted = Wanted::default();
        operation.custom(Some(&self.id), layout.bounds(), &mut wanted);
        let (ids, focused) = self.stops(tree, layout, renderer);
        let stop = match wanted.0 {
            Some(wanted) if ids.contains(&wanted) => None,
            _ => Some(focused.or(self.chosen).unwrap_or(0)),
        };
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.operate_on(stop, tree, layout, renderer, operation);
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let parts = self.parts.iter_mut().zip(&mut tree.children);
        for ((part, state), place) in parts.zip(layout.children()) {
            part.as_widget_mut().update(
                state, event, place, cursor, renderer, clipboard, shell, viewport,
            );
        }
        if shell.is_event_captured() {
            return;
        }
        let Some(direction) = Axis::Horizontal.direction(event) else {
            return;
        };
        let (ids, Some(from)) = self.stops(tree, layout, renderer) else {
            return;
        };
        // At an end the arrow has nowhere to go, and is the bar's all the same
        if let Some(to) = ids.get(direction.step(from, ids.len())) {
            let mut focus = operation::focusable::focus::<()>(to.clone());
            self.operate_on(None, tree, layout, renderer, &mut focus);
            crate::window::keyboard_target(to);
            shell.capture_event();
            frames::redraw(shell, Kind::Change);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let parts = self.parts.iter().zip(&tree.children);
        parts
            .zip(layout.children())
            .map(|((part, state), place)| {
                (part.as_widget()).mouse_interaction(state, place, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        use cosmic::iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let radius = theme.cosmic().corner_radii.radius_xl;
        let filled = |renderer: &mut Renderer, bounds, radius: [f32; 4], colour: Color| {
            let quad = renderer::Quad {
                bounds,
                border: Border {
                    radius: radius.into(),
                    ..Border::default()
                },
                snap: true,
                ..renderer::Quad::default()
            };
            renderer.fill_quad(quad, colour);
        };
        renderer.with_layer(clip, |renderer| {
            let ground = ground(theme);
            filled(renderer, bounds.shrink(OUTLINE), radius, ground);
            let parts = self.parts.iter().zip(&tree.children);
            for ((part, state), place) in parts.zip(layout.children()) {
                (part.as_widget()).draw(state, renderer, theme, style, place, cursor, viewport);
            }
            let line: Color = theme.cosmic().small_widget_divider().into();
            let count = self.parts.len();
            for (n, (place, enabled)) in layout.children().zip(&self.enabled).enumerate() {
                let part = place.bounds();
                if !enabled {
                    let wash = Color { a: 0.6, ..ground };
                    filled(renderer, part, part_corners(n, count, radius), wash);
                }
                // The chosen part's fill is the line on both of its sides
                let beside_chosen =
                    (self.chosen).is_some_and(|chosen| n == chosen || n == chosen + 1);
                if n > 0 && !beside_chosen {
                    let between = Rectangle {
                        width: part.width.min(1.0),
                        y: part.y + part.height * 0.16,
                        height: part.height * 0.68,
                        ..part
                    };
                    filled(renderer, between, [0.0; 4], line);
                }
            }
            // The bar's outline, inside its edge, round the parts
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius: radius.into(),
                        width: OUTLINE,
                        color: theme.cosmic().bg_divider().into(),
                    },
                    snap: true,
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let parts = &mut self.parts;
        overlay::from_children(parts, tree, layout, renderer, viewport, translation)
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let bounds = layout.bounds();
        let mut group = Node::new(Role::RadioGroup);
        group.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        if let Some(name) = &self.called {
            group.set_label(&**name);
        }
        if let Some(reason) = &self.reason {
            group.set_description(reason.clone());
        }
        let parts = self.parts.iter().zip(&tree.children);
        let parts = (parts.zip(layout.children()))
            .map(|((part, state), place)| part.as_widget().a11y_nodes(place, state, cursor));
        A11yTree::node_with_child_tree(A11yNode::new(group, self.id.clone()), A11yTree::join(parts))
    }
}

#[cfg(test)]
#[path = "segmented_control_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "segmented_control_press_tests.rs"]
mod press_tests;
