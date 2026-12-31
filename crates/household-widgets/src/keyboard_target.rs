// SPDX-License-Identifier: GPL-3.0-only

//! The household's keyboard-target outline, in one place.
//!
//! It is a thin dark-grey line, 1 px wide (rule 6a, 12 Nov). Every component
//! that shows one draws it by the one rule for contrast on a fill (13 Nov): on a
//! solid fill dark enough for that line to be indistinct there are two, 1 px of
//! white nearest the fill and then 1 px of dark. A border is part of its box,
//! drawn inside its edge and taking no layout room, so both strokes are inside
//! the edge (21 Nov; `spacing.rs`, "Borders take no room").
//!
//! [`draw_outline`] is the one drawing: the dark-grey stroke on the box's
//! own edge, and where `fill` is a solid fill the dark stroke would not
//! show on, a white stroke just inside it, nearest the fill. The fill is
//! what is actually displayed (the fill and any wash over it), never
//! worked out from the kind of control. Every button of the kit's draws it
//! on its box (`pressable.rs`) and the switch on its track. When it shows is
//! [`TargetState`]'s to say, for all of them, and which key activates the
//! control that has it is [`activation`]'s. Nothing is drawn outside the
//! control's box, and the box is the same size focused or not.

use cosmic::iced::advanced::renderer;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::{Color, Event, Rectangle, keyboard, window};
use cosmic::{Renderer, Theme};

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
/// A control hands it to iced's focus operations as the
/// [`Focusable`](operation::Focusable) it is. A change of what shows is
/// marked here, and the control asks for the frame that draws it in its next
/// update ([`take_redraw`](Self::take_redraw)). A focus operation can ask for
/// no frame itself, so what it changes is drawn at the next event the control
/// hears: after Tab, the key's own release.
pub(crate) struct TargetState {
    focused: bool,
    /// The window itself has the keyboard: neither another window nor a
    /// pop-up of this one has it
    window_has_keyboard: bool,
    /// What shows has changed, and no frame has been asked for it
    redraw: bool,
}

/// Without the focus, matching whether the current window has the keyboard:
/// iced tells a window when it loses it, and tells a control that is made later
/// nothing, so a control inside a `WindowUi` asks the window itself.
impl Default for TargetState {
    fn default() -> Self {
        Self {
            focused: false,
            window_has_keyboard: crate::window::window_has_keyboard().unwrap_or(true),
            redraw: false,
        }
    }
}

impl TargetState {
    /// Whether the outline is drawn
    pub(crate) fn shows(&self) -> bool {
        self.focused && crate::window::window_has_keyboard().unwrap_or(self.window_has_keyboard)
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

    /// Every change of the two facts: a frame is owed if what shows changes
    fn set(&mut self, focused: bool, window_has_keyboard: bool) {
        let was_shown = self.focused && self.window_has_keyboard;
        self.focused = focused;
        self.window_has_keyboard = window_has_keyboard;
        self.redraw |= (self.focused && self.window_has_keyboard) != was_shown;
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
        let has_keyboard = crate::window::window_has_keyboard().unwrap_or(self.window_has_keyboard);
        self.set(true, has_keyboard);
    }
    fn unfocus(&mut self) {
        self.set(false, self.window_has_keyboard);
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
/// A menu's row goes by this too, as it is a button. What Space and Enter do
/// in an open menu where no row takes them is the menu's to say (`popup.rs`):
/// they do nothing there, whatever is held with them.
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
    // In a layer of its own: a button draws its border in one, and this must
    // lie over it, not under
    renderer.with_layer(bounds, |renderer| {
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: cosmic::iced::Border {
                    color: dark,
                    width: 1.0,
                    radius,
                },
                snap: true,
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
                    snap: true,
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
