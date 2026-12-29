// SPDX-License-Identifier: GPL-3.0-only

//! The button that opens a menu as a part of a view: the kit's own button
//! (`crate::button`) that asks for a menu where another sends a message. One
//! leaf to the engine.

use super::{Leaf, Value};
use crate::Tip;
use crate::button::{Button, ButtonLook};
use crate::layout::Level;
use crate::window::{Toggle, menu_control};
use cosmic::Element;
use cosmic::widget::icon;

/// A button that opens a menu: the ⋮ of a row, or a button with a word and a
/// ▾. A second press closes the menu, and the button has the focus then.
///
/// **It says of no menu.** Its press asks, and the nearest part round it that
/// has a menu answers ([`IntoPart::menu`](super::IntoPart::menu)). So a ⋮ in a
/// row that has a menu opens the row's own, under the ⋮, and nothing more is
/// said. A button whose menu is another than that of the thing it stands in
/// is told it ([`IntoPart::opens`](super::IntoPart::opens)). Where neither is
/// said the button opens nothing, and
/// [`View::problems`](super::View::problems) says so.
///
/// Its value is its look and its words. It has one form, and is fixed: never
/// squeezed and never widened.
///
/// ```
/// use household_widgets::button::ButtonLook;
/// use household_widgets::view::{IntoPart, Menu, MenuButton, MenuItem, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     SortByName,
///     SortByDate,
/// }
///
/// fn sort<'a>() -> Part<'a, Message> {
///     let orders = Menu::new()
///         .item(MenuItem::new("Name", Message::SortByName))
///         .item(MenuItem::new("Date", Message::SortByDate));
///     MenuButton::new(ButtonLook::Tertiary, "Sort").named("sort").opens(orders)
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct MenuButton {
    /// None for the ⋮, which shows no word
    look: Option<ButtonLook>,
    words: String,
}

impl MenuButton {
    /// A button of `look` that shows `label` and, after it, a ▾.
    pub fn new(look: ButtonLook, label: impl Into<String>) -> Self {
        Self {
            look: Some(look),
            words: label.into(),
        }
    }

    /// The ⋮: an icon button, a control high and as wide. It shows no word,
    /// so `name` says what it opens ("More about Harbour lights"): in its
    /// tip, and to assistive technology.
    pub fn more(name: impl Into<String>) -> Self {
        Self {
            look: None,
            words: name.into(),
        }
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for MenuButton {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let words = self.words.clone();
        let button = match self.look {
            Some(look) => {
                Button::new(look, words).trailing_icon(icon::from_name("pan-down-symbolic"))
            }
            None => {
                let more = icon::from_name("view-more-symbolic").handle();
                Button::icon(icon::icon(more), words.clone(), Tip::text(words))
            }
        };
        menu_control(button.on_press(Toggle))
    }

    fn asks_for_a_menu(&self) -> bool {
        true
    }
}
