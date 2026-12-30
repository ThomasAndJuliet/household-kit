// SPDX-License-Identifier: GPL-3.0-only
//! Keyboard movement among an editor and ordered groups of controls.
//!
//! The native tree determines which configured controls exist after responsive
//! layout. Navigation itself is shared with other lists; this wrapper only
//! maps its results to native focus operations.
use crate::forward::InChild;
use crate::list_navigation::{Axis, Direction, Navigation};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};

use crate::focus::{FocusEffect, LeavesTheFocus, Wanted, give_focus, leaves_the_focus};
use crate::window::Owner;

pub struct Group {
    pub axis: Axis,
    pub ids: Vec<Id>,
}
impl Group {
    pub fn new(axis: Axis, ids: Vec<Id>) -> Self {
        Self { axis, ids }
    }
}

pub(crate) fn regions_owned<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    editor: Id,
    groups: Vec<Group>,
    owner: Owner,
) -> Element<'a, M> {
    Element::new(Regions {
        content,
        editor,
        groups,
        owner,
    })
}

struct Regions<'a, M> {
    content: Element<'a, M>,
    editor: Id,
    groups: Vec<Group>,
    owner: Owner,
}
#[derive(Default)]
struct State {
    groups: Vec<Navigation<Id>>,
    group: Option<Navigation<usize>>,
    owned: Option<Id>,
}
#[derive(Default)]
struct Probe {
    /// The control that had the focus when this was last asked. A group of
    /// several controls may be one stop, which shows an operation the one that
    /// Tab comes to: a strip of tabs. It shows them all to an operation that
    /// says it looks for one of them ([`Wanted`]). So that control is found while
    /// it is there, though it has lost the focus, and only one that is gone is
    /// missing
    owned: Option<Id>,
    present: Vec<Id>,
    focused: Option<Id>,
    any_focused: bool,
}
leaves_the_focus!(Probe);
impl LeavesTheFocus for Probe {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(wanted) = state.downcast_mut::<Wanted>() {
            wanted.0.clone_from(&self.owned);
        }
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, has_focus: bool) {
        if has_focus {
            self.any_focused = true;
        }
        if let Some(id) = id.filter(|_| bounds.width > 0.0 && bounds.height > 0.0) {
            self.present.push(id.clone());
            if has_focus {
                self.focused = Some(id.clone());
            }
        }
    }
}
impl<'a, M: Clone + 'a> Widget<M, Theme, Renderer> for Regions<'a, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations);
    #[cfg_attr(
        not(test),
        expect(
            clippy::indexing_slicing,
            reason = "the keyed items of the list's design: a group is a record with a key"
        )
    )]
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
        let anchors = self.owner.resolve();
        let menu_open = anchors
            .as_ref()
            .is_some_and(|anchors| !anchors.surfaces().is_empty());
        let target = |id: &Id| {
            if let Some(anchors) = &anchors {
                anchors.keyboard_target(id);
            }
        };
        let mut probe = Probe {
            owned: tree.state.downcast_ref::<State>().owned.clone(),
            ..Probe::default()
        };
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, &mut probe);
        let state = tree.state.downcast_mut::<State>();
        state
            .groups
            .resize_with(self.groups.len(), || Navigation::new(Axis::Horizontal));
        state.groups.truncate(self.groups.len());
        let mut group_entries = Vec::new();
        for (index, spec) in self.groups.iter().enumerate() {
            if state.groups[index].axis() != spec.axis {
                state.groups[index] = Navigation::new(spec.axis);
            }
            let entries: Vec<_> = spec
                .ids
                .iter()
                .filter(|id| probe.present.contains(id))
                .cloned()
                .collect();
            state.groups[index].reconcile(&entries);
            if !entries.is_empty() {
                group_entries.push(index);
            }
            if let Some(focused) = &probe.focused {
                state.groups[index].set_current(focused);
            }
        }
        let group = state
            .group
            .get_or_insert_with(|| Navigation::new(Axis::Horizontal));
        group.reconcile(&group_entries);
        let mut focused_group = probe
            .focused
            .as_ref()
            .and_then(|id| self.groups.iter().position(|group| group.ids.contains(id)));
        if let Some(index) = focused_group {
            group.set_current(&index);
            state.owned = probe.focused.clone();
        } else if probe.any_focused {
            state.owned = None;
        } else if !menu_open && let Some(previous) = state.owned.clone() {
            if !probe.present.contains(&previous) {
                // Responsive forms may replace a whole group with one
                // control. Repair focus only when no other native target
                // owns it and the old target genuinely disappeared. Nobody went
                // to the control that stands in, so nothing scrolls to it.
                if let Some(index) = group.current().copied()
                    && let Some(id) = state.groups[index]
                        .current()
                        .cloned()
                        .or_else(|| state.groups[index].navigate(Direction::First).cloned())
                {
                    let mut focus = give_focus(Some(id.clone()), FocusEffect::GivesBack);
                    self.content.as_widget_mut().operate_in(
                        &mut tree.children,
                        layout,
                        renderer,
                        &mut focus,
                    );
                    target(&id);
                    state.owned = Some(id.clone());
                    probe.focused = Some(id);
                    focused_group = Some(index);
                    crate::frames::redraw(shell, crate::frames::Kind::Change);
                }
            } else {
                // The old control remains present but was unfocused by
                // another region; never claim focus back from that region.
                state.owned = None;
            }
        }
        let key = match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(key),
                modifiers,
                ..
            }) => Some((*key, *modifiers)),
            _ => None,
        };
        use keyboard::key::Named;
        let mut destination = None;
        if let Some((Named::F6, modifiers)) =
            key.filter(|(_, m)| !m.control() && !m.alt() && !m.logo())
        {
            if probe.focused.as_ref() == Some(&self.editor) {
                let index = group.current().copied().or_else(|| {
                    group
                        .navigate(if modifiers.shift() {
                            Direction::Last
                        } else {
                            Direction::First
                        })
                        .copied()
                });
                if let Some(index) = index {
                    destination = state.groups[index].current().cloned().or_else(|| {
                        state.groups[index]
                            .navigate(if modifiers.shift() {
                                Direction::Last
                            } else {
                                Direction::First
                            })
                            .cloned()
                    });
                }
            } else if focused_group.is_some() {
                destination = Some(self.editor.clone());
            }
        }
        if destination.is_none() {
            self.content.as_widget_mut().update_in(
                &mut tree.children,
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                return;
            }
            if let (Some(index), Some((key, modifiers))) = (focused_group, key)
                && !modifiers.control()
                && !modifiers.alt()
                && !modifiers.logo()
            {
                destination = match key {
                    Named::Tab => group
                        .navigate(if modifiers.shift() {
                            Direction::Previous
                        } else {
                            Direction::Next
                        })
                        .copied()
                        // At the last group Tab is not a key of the regions': it
                        // goes on to what comes after them
                        .filter(|next| *next != index)
                        .and_then(|i| {
                            state.groups[i]
                                .current()
                                .cloned()
                                .or_else(|| state.groups[i].navigate(Direction::First).cloned())
                        }),
                    _ => (self.groups[index].axis)
                        .direction(event)
                        .and_then(|direction| state.groups[index].navigate(direction).cloned()),
                };
            }
        }
        if let Some(id) = destination {
            state.owned = (id != self.editor).then(|| id.clone());
            let mut focus = operation::focusable::focus::<()>(id.clone());
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                layout,
                renderer,
                &mut focus,
            );
            target(&id);
            shell.capture_event();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::Button;
    use crate::switch_tests::{Flip, Window, alone, enter, key};
    use cosmic::iced::keyboard::{Key, key::Named};

    /// Tab goes from one group of the regions to the next, and at the last it is
    /// passed on, so that a person gets out. Shift+Tab does so at the first
    #[test]
    fn tab_goes_among_the_groups_and_on_past_the_last() {
        let view = || -> Element<'static, Flip> {
            let button = |name: &'static str| -> Element<'static, Flip> {
                let button = Button::secondary("Go").id(Id::new(name));
                button.on_press((name, true)).into()
            };
            let content = cosmic::widget::row::with_children(vec![
                button("oak"),
                button("elm"),
                button("moss"),
            ]);
            let group = |ids: &[&'static str]| {
                let ids = ids.iter().map(|id| Id::new(*id));
                Group::new(Axis::Horizontal, ids.collect())
            };
            let groups = vec![group(&["oak", "elm"]), group(&["moss"])];
            let editor = Id::new("an editor that is not there");
            regions_owned(content.into(), editor, groups, Owner::WindowIfAny)
        };
        let mut window = Window::new(view);
        window.tab();
        let tab = |modifiers| key(Key::Named(Named::Tab), modifiers, false);
        let has_it = |window: &mut Window, name| {
            let heard = window.send(key(enter(), alone(), false));
            assert_eq!(heard.messages, [(name, true)]);
        };
        has_it(&mut window, "oak");
        assert!(window.send(tab(alone())).captured);
        has_it(&mut window, "moss");
        assert!(!window.send(tab(alone())).captured, "past the last");
        has_it(&mut window, "moss");
        let back = keyboard::Modifiers::SHIFT;
        assert!(window.send(tab(back)).captured);
        has_it(&mut window, "oak");
        assert!(!window.send(tab(back)).captured, "before the first");
    }
}
