// SPDX-License-Identifier: GPL-3.0-only

//! The household's keyboard-target outline, in one place.
//!
//! Juliet's decisions (rule 6a): 12 Nov, "the thin dark-grey keyboard-target
//! outline ... 1px inside the row bounds"; 13 Nov, approved and generalised:
//! "wherever a component provides a keyboard-target outline, use the shared
//! on-fill contrast rule", and on a solid fill dark enough for the normal
//! stroke to be indistinct, "1px white nearest the fill, then 1px dark".
//! 21 Nov: a border is part of its box, drawn inside its edge and taking no
//! layout room, so both strokes are inside the edge (household padding
//! system, section 4a).
//!
//! [`draw_outline`] is the one drawing: the dark-grey stroke on the box's
//! own edge, and where `fill` is a solid fill the dark stroke would not
//! show on, a white stroke just inside it, nearest the fill. The fill is
//! resolved from what is actually displayed (the fill and any wash over it:
//! [`displayed_solid`]), never from the kind of control. [`Target`] wraps a
//! native button, finds when it has the keyboard's focus and draws this
//! over it: every button look, a split button's parts and a navigation
//! entry are it. The switch has the focus itself and draws it on its track.
//! When it shows is [`TargetState`]'s to say, for all of them, and which key
//! activates the control that has it is [`activation`]'s. Nothing is
//! drawn outside the control's box, and the box is the same size focused or
//! not.

use cosmic::iced::advanced::widget::{Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Background, Color, Event, Length, Rectangle, Size, Vector, keyboard, window};
use cosmic::theme;
use cosmic::widget::button;
use cosmic::{Element, Renderer, Theme};

use crate::forward::InChild;
use crate::frames::{self, Kind};

// Contrast is resolved from what the native class actually draws. A translucent
// fill depends on its containing surface, so it retains the shared neutral line.
pub(crate) fn displayed_solid(style: &button::Style) -> Option<Color> {
    let Some(Background::Color(fill)) = style.background else {
        return None;
    };
    if fill.a < 1.0 {
        return None;
    }
    Some(
        style
            .overlay
            .map_or(fill, |overlay| crate::kept::flat(overlay, fill)),
    )
}

pub(crate) struct Target<'a, M> {
    pub(crate) content: Element<'a, M>,
    /// The native class the wrapped button draws with: what its fill is
    /// shown as, and its corners
    pub(crate) class: theme::Button,
    /// Whether the button can be pressed; a disabled one draws its disabled fill
    pub(crate) enabled: bool,
}

/// Whether a control has the keyboard's focus, and whether that shows: the
/// one rule of the outline, for every control that draws it.
///
/// The outline says where a key will go, so it shows while the control has
/// the focus and its window *itself* has the keyboard
/// ([`shows`](Self::shows)). A window behind others gets no keys, and nor
/// does one while a pop-up of its own has the keyboard: the pop-up gets
/// them. In both the control keeps the focus, and the outline comes back
/// with the keyboard.
///
/// That is not the fact the frame policy goes by. Whether a mark may move is
/// decided by the window's being *in front*
/// ([`Presence`](crate::frames::Presence)), and a window whose own pop-up
/// has the keyboard is in front: a busy mark in it goes on, while no outline
/// in it is right.
///
/// Two kinds of control hold it:
///
/// - One of the kit's own ([`switch`](crate::switch)) has the focus *here*:
///   it hands this to iced's focus operations as the
///   [`Focusable`](operation::Focusable) it is.
/// - [`Target`], round a native button, has a *copy*: the button has the
///   focus, and `Target` writes down whether it has after every event and
///   operation ([`set_focused`](Self::set_focused)).
///
/// Either way a change of what shows is marked here, and the control asks
/// for the frame that draws it in its next update
/// ([`take_redraw`](Self::take_redraw)). A focus operation can ask for no
/// frame itself, so what it changes is drawn at the next event the control
/// hears: after Tab, the key's own release.
pub(crate) struct TargetState {
    focused: bool,
    /// The window itself has the keyboard: neither another window nor a
    /// pop-up of this one has it
    window_has_keyboard: bool,
    /// What shows has changed, and no frame has been asked for it
    redraw: bool,
}

/// Without the focus, in a window that has the keyboard: iced tells a window
/// when it loses it, and tells a control that is made later nothing
impl Default for TargetState {
    fn default() -> Self {
        Self {
            focused: false,
            window_has_keyboard: true,
            redraw: false,
        }
    }
}

impl TargetState {
    /// Whether the outline is drawn
    pub(crate) fn shows(&self) -> bool {
        self.focused && self.window_has_keyboard
    }

    /// Hears `event`, any event, for the window's losing the keyboard and
    /// its having it back
    pub(crate) fn hear(&mut self, event: &Event) {
        match event {
            Event::Window(window::Event::Unfocused) => self.set(self.focused, false),
            Event::Window(window::Event::Focused) => self.set(self.focused, true),
            _ => {}
        }
    }

    /// Whether the control has the focus, from one that has only been told
    pub(crate) fn set_focused(&mut self, focused: bool) {
        self.set(focused, self.window_has_keyboard);
    }

    /// Every change of the two facts: a frame is owed if what shows changes
    fn set(&mut self, focused: bool, window_has_keyboard: bool) {
        let shown = self.shows();
        self.focused = focused;
        self.window_has_keyboard = window_has_keyboard;
        self.redraw |= self.shows() != shown;
    }

    /// Whether a frame is owed for a change of what shows; it is no longer
    /// owed once this has been asked
    pub(crate) fn take_redraw(&mut self) -> bool {
        std::mem::take(&mut self.redraw)
    }
}

impl operation::Focusable for TargetState {
    fn is_focused(&self) -> bool {
        self.focused
    }
    fn focus(&mut self) {
        self.set_focused(true);
    }
    fn unfocus(&mut self) {
        self.set_focused(false);
    }
}

/// A press of the key that activates the control with the focus
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Activation {
    /// The key went down
    Pressed,
    /// It is held, and repeats
    Held,
}

/// Whether `event` is the key that activates the control with the focus:
/// Space or Enter, with no modifier. Whether the control has the focus, and
/// what it makes of a key that is held, is the control's own to say.
///
/// Space comes from the toolkit as a character, `" "`, and not as a named
/// key.
///
/// A menu goes by a key map of its own (`popup.rs`): there Space and Enter
/// choose among rows, as one of its keys among others, and Shift does not
/// stop them. That is another rule, and is not stated here.
pub(crate) fn activation(event: &Event) -> Option<Activation> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    }) = event
    else {
        return None;
    };
    let activates = match key {
        keyboard::Key::Named(key) => *key == keyboard::key::Named::Enter,
        keyboard::Key::Character(key) => key.as_str() == " ",
        keyboard::Key::Unidentified => false,
    };
    (activates && modifiers.is_empty()).then_some(match repeat {
        true => Activation::Held,
        false => Activation::Pressed,
    })
}

#[derive(Default)]
struct Probe(bool);
impl Operation for Probe {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
        f(self);
    }
    fn focusable(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        _: Rectangle,
        focus: &mut dyn operation::Focusable,
    ) {
        self.0 |= focus.is_focused();
    }
}
impl<M> Target<'_, M> {
    fn probe(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer) {
        let mut probe = Probe::default();
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, &mut probe);
        tree.state
            .downcast_mut::<TargetState>()
            .set_focused(probe.0);
    }
}
impl<M> Widget<M, Theme, Renderer> for Target<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<TargetState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(TargetState::default())
    }
    forward_widget!(M, Theme, Renderer; children, diff, size, size_hint, layout, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        op: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, op);
        self.probe(tree, layout, renderer);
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
        tree.state.downcast_mut::<TargetState>().hear(event);
        self.probe(tree, layout, renderer);
        // What changed in a frame is drawn in that frame
        let owed = tree.state.downcast_mut::<TargetState>().take_redraw();
        if owed && !matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            frames::redraw(shell, Kind::Change);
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
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        if !tree.state.downcast_ref::<TargetState>().shows() {
            return;
        }
        let bounds = layout.bounds();
        use cosmic::widget::button::Catalog;
        let appearance = if !self.enabled {
            theme.disabled(&self.class)
        } else if cursor.is_over(bounds) {
            theme.hovered(false, false, &self.class)
        } else {
            theme.active(false, false, &self.class)
        };
        draw_outline(
            renderer,
            bounds,
            appearance.border_radius,
            displayed_solid(&appearance),
            theme,
        );
    }
}

/// The keyboard-target outline on `bounds`, inside its edge: the household's
/// dark-grey stroke on the edge, and on a `fill` that is solid and dark
/// enough for that stroke to be indistinct a white stroke inside it, nearest
/// the fill. `radius` is the box's own corner radii
pub(crate) fn draw_outline(
    renderer: &mut Renderer,
    bounds: Rectangle,
    radius: cosmic::iced::border::Radius,
    fill: Option<Color>,
    theme: &Theme,
) {
    use cosmic::iced::advanced::Renderer as _;
    let dark = crate::menu_parts::RowContour::Rounded
        .target_border(theme)
        .color;
    let double = fill.is_some_and(|fill| {
        household_tones::lighter_on(household_tones::Srgb::new(fill.r, fill.g, fill.b))
    });
    // In a layer of its own: a native button draws its border in one, and
    // this must lie over it, not under
    renderer.with_layer(bounds, |renderer| {
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: cosmic::iced::Border {
                    color: dark,
                    width: 1.0,
                    radius,
                },
                ..Default::default()
            },
            Color::TRANSPARENT,
        );
        if double {
            let [tl, tr, br, bl]: [f32; 4] = radius.into();
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + 1.0,
                        y: bounds.y + 1.0,
                        width: (bounds.width - 2.0).max(0.0),
                        height: (bounds.height - 2.0).max(0.0),
                    },
                    border: cosmic::iced::Border {
                        color: Color::WHITE,
                        width: 1.0,
                        radius: [
                            (tl - 1.0).max(0.0),
                            (tr - 1.0).max(0.0),
                            (br - 1.0).max(0.0),
                            (bl - 1.0).max(0.0),
                        ]
                        .into(),
                    },
                    ..Default::default()
                },
                Color::TRANSPARENT,
            );
        }
    });
}

#[cfg(test)]
#[path = "keyboard_target_tests.rs"]
mod tests;
