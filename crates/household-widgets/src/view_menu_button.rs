// SPDX-License-Identifier: GPL-3.0-only

//! The button that opens a menu as a part of a view: one of the kit's buttons
//! (`super::button`) that asks for a menu where another sends a message. One
//! leaf to the engine.

use super::{ActionButton, Beside, IconButton, Leaf, Mistake, Reason, TipText, Value, unnamed};
use crate::button::ButtonLook;
use crate::layout::Level;
use crate::window::{Toggle, menu_control};
use cosmic::Element;
use cosmic::widget::icon;

/// A button that opens a menu: the ⋮ of a row, or a button with a word and a
/// ▾. A second press closes the menu. It is drawn pressed while the menu it
/// opened is open. Once a key has closed it the button has
/// the focus.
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
    /// Why it opens nothing now, where it does not
    reason: Reason,
}

impl MenuButton {
    /// A button of `look` that shows `label` and, after it, a ▾.
    pub fn new(look: ButtonLook, label: impl Into<String>) -> Self {
        Self {
            look: Some(look),
            words: label.into(),
            reason: Reason::default(),
        }
    }

    /// The ⋮: an [`IconButton`]. Its `name` says what it opens ("More about
    /// Harbour lights").
    pub fn more(name: impl Into<String>) -> Self {
        Self {
            look: None,
            words: name.into(),
            reason: Reason::default(),
        }
    }

    /// It cannot be pressed now, for `reason`, as an
    /// [`ActionButton`] ([`ActionButton::disabled`]).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// The kit's button that this is
    fn button(&self) -> Shown {
        let words = self.words.as_str();
        let reason = self.reason.clone();
        match self.look {
            Some(look) => {
                let button = ActionButton::new(look, words, Toggle).opening_a_menu();
                Shown::Label(button.disabled(reason))
            }
            None => {
                let more = icon::from_name("view-more-symbolic");
                Shown::Icon(IconButton::new(more, words, Toggle).disabled(reason))
            }
        }
    }
}

/// The button that asks for the menu
enum Shown {
    Label(ActionButton<Toggle>),
    Icon(IconButton<Toggle>),
}

impl<'a, Message: 'a> Leaf<'a, Message> for MenuButton {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, form: Level, beside: &Beside) -> Element<'a, Message> {
        menu_control(match self.button() {
            Shown::Label(button) => button.view_beside(form, beside),
            Shown::Icon(button) => button.view_beside(form, beside),
        })
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        match self.button() {
            Shown::Label(button) => button.tip(form, width, said),
            Shown::Icon(button) => button.tip(form, width, said),
        }
    }

    fn asks_for_a_menu(&self) -> bool {
        true
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.words));
        mistakes.extend(self.reason.mistake());
        mistakes
    }
}
