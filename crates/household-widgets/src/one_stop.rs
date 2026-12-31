// SPDX-License-Identifier: GPL-3.0-only

//! Several parts that are one stop of the keyboard: a bar of choices, the sections
//! of an application, the tabs of a strip.
//!
//! Tab comes to one of the parts and goes on past the others. The arrows go among
//! them, and Home and End to the ends. Going to a part does not press it.
//!
//! **What has the focus is the part** ([`crate::press`]), and nobody keeps a copy of
//! it: a [`OneStop`] asks the parts. A part is an element with a
//! [`Pressable`](crate::pressable) in it, whatever is round that: a tip, a line, what
//! an application puts there. What can have the focus first in it is the part's own
//! button, and the part is known by its place. What else in it could have the focus
//! (the close button of a tab) is not shown to the keyboard.
//!
//! **What holds the parts** lays them out, draws them, and brings a part into sight.
//! It makes a [`OneStop`] in each call and hands it the parts ([`Parts`]):
//!
//! - in `diff`, [`OneStop::diff`] compares them with what was there. If the part that
//!   has the focus goes, the one now at its place has it, or the last;
//! - in `operate`, [`OneStop::operate`] hands them an operation, which sees one stop;
//! - in `update`, after they have had the event, [`OneStop::update`] takes the keys
//!   that are the group's.
//!
//! The window tells the tips by itself that a key moved the focus
//! ([`crate::popup`]), so nothing of that is here.

use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, mouse};
use cosmic::iced::{Event, Rectangle, Vector, window};
use cosmic::{Element, Renderer};

use crate::focus::{LeavesTheFocus, Wanted, leaves_the_focus};
use crate::list_navigation::{Axis, Direction};
use crate::pressable;

/// Which arrow keys move within a one-stop group
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keys {
    /// Arrows along one axis (Left/Right or Up/Down), plus Home and End
    Along(Axis),
    /// Arrows along either axis (Up/Left previous, Down/Right next), plus Home
    /// and End: used by radio groups
    EitherWay,
}

impl Keys {
    /// Where `event` moves within a group using these keys
    pub(crate) fn direction(self, event: &Event) -> Option<Direction> {
        match self {
            Self::Along(axis) => axis.direction(event),
            Self::EitherWay => Axis::Vertical
                .direction(event)
                .or_else(|| Axis::Horizontal.direction(event)),
        }
    }
}

/// The parts of a group, with their trees and their places, as what holds them has
/// them in a call. The three are in one order; what is after the last part in the
/// other two is not looked at
pub(crate) struct Parts<'p, 'a, M> {
    pub(crate) elements: &'p mut [Element<'a, M>],
    pub(crate) trees: &'p mut [Tree],
    pub(crate) layout: Layout<'p>,
    pub(crate) renderer: &'p Renderer,
}

impl<M> Parts<'_, '_, M> {
    /// Hands each part to `visit`, by its number, as an operation can be handed to it
    fn each(&mut self, mut visit: impl FnMut(usize, &mut dyn FnMut(&mut dyn Operation))) {
        let offset = self.layout.virtual_offset();
        let parts = self.elements.iter_mut().zip(&mut *self.trees);
        for (at, ((part, tree), place)) in parts.zip(self.layout.children()).enumerate() {
            let place = place.with_virtual_offset(offset);
            visit(at, &mut |operation| {
                (part.as_widget_mut()).operate(tree, place, self.renderer, operation);
            });
        }
    }

    /// The stop in each part
    fn stops(&mut self) -> Vec<Stop> {
        let mut stops = Vec::with_capacity(self.elements.len());
        self.each(|_, part| {
            let mut stop = Stop::default();
            part(&mut stop);
            stops.push(stop);
        });
        stops
    }

    /// The part that has the focus
    pub(crate) fn focused(&mut self) -> Option<usize> {
        self.stops().iter().position(|stop| stop.has_focus)
    }
}

/// What can have the focus first in a part, which is the part's own button
#[derive(Default)]
struct Stop {
    id: Option<Id>,
    has_focus: bool,
    is_found: bool,
}

leaves_the_focus!(Stop);
impl LeavesTheFocus for Stop {
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, has_focus: bool) {
        if !std::mem::replace(&mut self.is_found, true) {
            self.id = id.cloned();
            self.has_focus = has_focus;
        }
    }
}

/// How the keyboard goes among the parts of a group (see the module's
/// documentation). It keeps nothing from one call to the next
pub(crate) struct OneStop {
    /// Which arrow keys move among the parts
    pub(crate) keys: Keys,
    /// The part that Tab comes to: the chosen one, or the current one. If there is
    /// none, it is the first
    pub(crate) chosen: Option<usize>,
}

impl OneStop {
    /// Compares the trees of the holder with its new `parts`, and keeps the place
    /// of the keyboard. The focus is in the tree of the part that has it and goes with
    /// that: the next key would go nowhere, and Tab would begin at the top of the
    /// window.
    ///
    /// It is for parts that are known by their place. What a part with a name keeps is
    /// not in the tree here (`pressable::kept`), so whether one that goes had the focus
    /// cannot be seen: the tab strip leaves that to
    /// [`focus_regions`](crate::focus_regions)
    pub(crate) fn diff<M>(tree: &mut Tree, parts: &mut [Element<'_, M>]) {
        let place = tree.children.iter().position(pressable::has_focus);
        tree.diff_children(parts);
        if let Some(place) = place
            && !tree.children.iter().any(pressable::has_focus)
            && let Some(last) = tree.children.len().checked_sub(1)
            && let Some(part) = tree.children.get_mut(place.min(last))
        {
            pressable::take_focus(part);
        }
    }

    /// Hands `operation` to the parts, for which one of them alone can have the
    /// focus: the one that has it, or else the chosen one. All else that it asks about
    /// is there. A part that is not `in_sight` is there for the focus alone.
    ///
    /// One that gives the focus to a part by its name ([`Wanted`]) is handed them
    /// all as they are
    pub(crate) fn operate<M>(
        &self,
        mut parts: Parts<'_, '_, M>,
        in_sight: impl Fn(usize) -> bool,
        operation: &mut dyn Operation,
    ) {
        let stops = parts.stops();
        let mut wanted = Wanted::default();
        operation.custom(None, parts.layout.bounds(), &mut wanted);
        if wanted.0.is_some() && stops.iter().any(|stop| stop.id == wanted.0) {
            parts.each(|_, part| part(operation));
            return;
        }
        let focused = stops.iter().position(|stop| stop.has_focus);
        let stop = focused.or(self.chosen).unwrap_or(0);
        parts.each(|at, part| {
            if at == stop || in_sight(at) {
                part(&mut InAPart {
                    operation: &mut *operation,
                    is_open: &mut (at == stop),
                });
            }
        });
    }

    /// Takes `event`, which the parts have had, if it is a key that goes among them
    /// and one of them has the focus. The answer is the part that has it now, if so.
    /// At an end a key goes nowhere, and is the group's all the same
    pub(crate) fn update<M>(
        &self,
        mut parts: Parts<'_, '_, M>,
        event: &Event,
        shell: &mut Shell<'_, M>,
    ) -> Option<usize> {
        let direction = self.keys.direction(event)?;
        if shell.is_event_captured() {
            return None;
        }
        let stops = parts.stops();
        let from = stops.iter().position(|stop| stop.has_focus)?;
        shell.capture_event();
        let to = direction.step(from, stops.len());
        let id = stops.get(to)?.id.clone()?;
        let mut focus = operation::focusable::focus::<()>(id);
        parts.each(|_, part| part(&mut focus));
        crate::frames::redraw(shell, crate::frames::Kind::Change);
        Some(to)
    }

    /// Runs `operation` over every part in `elements` as one container whose
    /// focus stop is chosen by this [`OneStop`].
    pub(crate) fn operate_children<M>(
        &self,
        elements: &mut [Element<'_, M>],
        trees: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            let parts = Parts {
                elements,
                trees,
                layout,
                renderer,
            };
            self.operate(parts, |_| true, operation);
        });
    }

    /// Delivers `event` to every part in `elements`, then takes any key that
    /// moves focus within this [`OneStop`].
    #[expect(clippy::too_many_arguments, reason = "the toolkit's own signature")]
    pub(crate) fn update_children<M>(
        &self,
        elements: &mut [Element<'_, M>],
        trees: &mut [Tree],
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) -> Option<usize> {
        let offset = layout.virtual_offset();
        for ((part, state), place) in elements.iter_mut().zip(&mut *trees).zip(layout.children()) {
            let place = place.with_virtual_offset(offset);
            part.as_widget_mut().update(
                state, event, place, cursor, renderer, clipboard, shell, viewport,
            );
        }
        let parts = Parts {
            elements,
            trees,
            layout,
            renderer,
        };
        self.update(parts, event, shell)
    }

    /// The pointer interaction over `elements`.
    pub(crate) fn mouse_interaction_children<M>(
        elements: &[Element<'_, M>],
        trees: &[Tree],
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let offset = layout.virtual_offset();
        elements
            .iter()
            .zip(trees)
            .zip(layout.children())
            .map(|((part, state), place)| {
                let place = place.with_virtual_offset(offset);
                part.as_widget()
                    .mouse_interaction(state, place, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    /// A `Role::RadioGroup` accessibility tree with `size_of_set` on the group
    /// and 0-based `position_in_set` on each `Role::RadioButton` inside it.
    #[cfg(feature = "a11y")]
    pub(crate) fn radio_group_a11y<M>(
        id: &Id,
        name: Option<&str>,
        reason: Option<&str>,
        elements: &[Element<'_, M>],
        trees: &[Tree],
        layout: Layout<'_>,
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
        if let Some(name) = name.filter(|name| !name.trim().is_empty()) {
            group.set_label(name);
        }
        if let Some(reason) = reason {
            group.set_description(reason);
        }
        group.set_size_of_set(elements.len());
        let parts = elements
            .iter()
            .zip(trees)
            .zip(layout.children())
            .enumerate()
            .map(|(at, ((part, state), place))| {
                let mut told = part.as_widget().a11y_nodes(place, state, cursor);
                let mark_place = |node: &mut A11yNode| {
                    let node = node.node_mut();
                    if node.role() == Role::RadioButton {
                        node.set_position_in_set(at);
                    }
                };
                told.root_mut().iter_mut().for_each(mark_place);
                told.children_mut().iter_mut().for_each(mark_place);
                told
            });
        A11yTree::node_with_child_tree(A11yNode::new(group, id.clone()), A11yTree::join(parts))
    }
}

/// An operation in one part. The focus can come to the first there that can have it,
/// if the part is the stop, and to nothing else
struct InAPart<'o> {
    operation: &'o mut dyn Operation,
    /// The part is the stop, and what can have the focus in it was not met yet
    is_open: &'o mut bool,
}

impl Operation for InAPart<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let is_open = &mut *self.is_open;
        self.operation.traverse(&mut |operation| {
            operate(&mut InAPart {
                operation,
                is_open: &mut *is_open,
            });
        });
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if std::mem::take(self.is_open) {
            self.operation.focusable(id, bounds, state);
        }
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.operation.container(id, bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        (self.operation).scrollable(id, bounds, content, translation, state);
    }
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::TextInput,
    ) {
        self.operation.text_input(id, bounds, state);
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.operation.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        self.operation.custom(id, bounds, state);
    }
    fn set_window_id(&mut self, id: window::Id) {
        self.operation.set_window_id(id);
    }
    fn pre_operation(&mut self, id: Option<&Id>) {
        self.operation.pre_operation(id);
    }
}

#[cfg(test)]
#[path = "one_stop_tests.rs"]
mod tests;
