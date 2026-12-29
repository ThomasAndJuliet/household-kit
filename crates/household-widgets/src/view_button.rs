// SPDX-License-Identifier: GPL-3.0-only

//! The buttons as parts of a view: an action with its words
//! ([`ActionButton`]), an action that is an icon alone ([`IconButton`]), and
//! an icon that is on or off ([`IconToggle`]). Each is a value that draws
//! itself with the kit's one button (`crate::button`), which says how a button
//! looks and what it does. One leaf each to the engine.

use super::{Leaf, On, TipText, Value};
use crate::button::{Button, ButtonLook};
use crate::layout::Level;
use crate::spacing::toggle_height;
use crate::tooltip::Tip;
use cosmic::Element;
use cosmic::widget::tooltip::Position;
use cosmic::widget::{self, icon};

/// A button that says in words what a press of it does.
///
/// The five looks are the kit's ([`ButtonLook`]): the one main action of a
/// view, the actions beside it, one of little weight, one that cannot be
/// undone, and one of that kind kept out of the way.
///
/// **It is fixed**, never squeezed and never widened. **With an icon it has a
/// second, smaller form**, the icon alone in a square a control high, whose tip
/// is then the label. No view asks for that form: a stage at a lower level has
/// it ([`Part::at`](super::Part::at)), and the engine chooses the stage.
///
/// ```
/// use household_widgets::view::{ActionButton, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Copy,
/// }
///
/// fn copy<'a>(has_copied: bool, nothing_to_copy: Option<&str>) -> Part<'a, Message> {
///     ActionButton::secondary(if has_copied { "Copied" } else { "Copy" }, Message::Copy)
///         .other_labels(["Copy", "Copied"])
///         .disabled(nothing_to_copy)
///         .into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct ActionButton<Message> {
    look: ButtonLook,
    label: String,
    other_labels: Vec<String>,
    icon: Option<icon::Handle>,
    /// A ▾ after the label: the press opens a menu
    /// ([`MenuButton`](super::MenuButton)).
    opens_a_menu: bool,
    press: On<Message>,
    /// Why it cannot be pressed now, where it cannot
    reason: Option<String>,
}

impl<Message> ActionButton<Message> {
    /// A button of `look` that reads `label` and sends `message` when it is
    /// pressed.
    pub(super) fn new(look: ButtonLook, label: impl Into<String>, message: Message) -> Self {
        Self {
            look,
            label: label.into(),
            other_labels: Vec::new(),
            icon: None,
            opens_a_menu: false,
            press: On::message(message),
            reason: None,
        }
    }

    /// The one main action of a view or a dialog.
    pub fn primary(label: impl Into<String>, message: Message) -> Self {
        Self::new(ButtonLook::Primary, label, message)
    }

    /// One of the other actions beside it.
    pub fn secondary(label: impl Into<String>, message: Message) -> Self {
        Self::new(ButtonLook::Secondary, label, message)
    }

    /// An action of little weight.
    pub fn tertiary(label: impl Into<String>, message: Message) -> Self {
        Self::new(ButtonLook::Tertiary, label, message)
    }

    /// What cannot be undone.
    pub fn destructive(label: impl Into<String>, message: Message) -> Self {
        Self::new(ButtonLook::Destructive, label, message)
    }

    /// What cannot be undone and is seldom wanted, kept out of the way.
    pub fn tertiary_destructive(label: impl Into<String>, message: Message) -> Self {
        Self::new(ButtonLook::TertiaryDestructive, label, message)
    }

    /// With `icon` before the label, and alone in the smaller form.
    pub fn icon(mut self, icon: impl Into<icon::Handle>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// With room for each of `labels`, the ones it has in its other states
    /// (Copy, then Copied): it is as wide as the widest whichever it shows.
    pub fn other_labels<L: Into<String>>(mut self, labels: impl IntoIterator<Item = L>) -> Self {
        self.other_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// It cannot be pressed now, for `reason`, which is its tip. The reason is
    /// a text, or an `Option` of one: with `None` nothing is in the way, and
    /// the button is as it was.
    pub fn disabled(mut self, reason: impl Into<TipText>) -> Self {
        self.reason = reason.into().words().map(str::to_owned);
        self
    }

    /// With a ▾ after the label, as its press opens a menu.
    pub(super) fn opening_a_menu(mut self) -> Self {
        self.opens_a_menu = true;
        self
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for ActionButton<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let is_the_icon_alone = self.icon.is_some() && form >= Level::Strong;
        let press = match self.reason {
            Some(_) => None,
            None => self.press.get(),
        };
        let mut button = Button::new(self.look, self.label.clone())
            .other_labels(self.other_labels.clone())
            .compact(is_the_icon_alone)
            .on_press_maybe(press);
        if let Some(icon) = self.icon.clone() {
            button = button.leading_icon(icon);
        }
        if self.opens_a_menu {
            button = button.trailing_icon(icon::from_name("pan-down-symbolic"));
        }
        // The words that are not shown, and the reason, each on its line
        let label = is_the_icon_alone.then_some(&self.label);
        let says: Vec<&str> = (label.into_iter().chain(&self.reason))
            .map(String::as_str)
            .collect();
        if !says.is_empty() {
            button = button.tooltip(Tip::text(says.join("\n")), Position::Bottom);
        }
        button.into()
    }

    fn forms(&self) -> &'static [Level] {
        match self.icon {
            Some(_) => &[Level::Preferred, Level::Strong],
            None => &[Level::Preferred],
        }
    }
}

/// A button that is an icon alone, in a square a control high. It is fixed.
///
/// It shows no word, so it has a name, which says what a press of it does:
/// assistive technology reads it, and it is the button's tip.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{IconButton, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Remove,
/// }
///
/// fn remove<'a>() -> Part<'a, Message> {
///     let bin = icon::from_name("user-trash-symbolic");
///     IconButton::new(bin, "Remove", Message::Remove)
///         .tooltip("Remove the harbour from the list")
///         .into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct IconButton<Message> {
    icon: icon::Handle,
    name: String,
    /// What its tip says, where that is not its name
    tip: Option<String>,
    press: On<Message>,
}

impl<Message> IconButton<Message> {
    /// A button that shows `icon`, is called `name` and sends `message` when
    /// it is pressed.
    pub fn new(icon: impl Into<icon::Handle>, name: impl Into<String>, message: Message) -> Self {
        Self {
            icon: icon.into(),
            name: name.into(),
            tip: None,
            press: On::message(message),
        }
    }

    /// With `words` for its tip in place of its name: where more is to be said
    /// than what it is called.
    pub fn tooltip(mut self, words: impl Into<String>) -> Self {
        self.tip = Some(words.into());
        self
    }

    /// The kit's button that this is
    fn button<'a>(&self) -> Button<'a, Message>
    where
        Message: Clone + 'a,
    {
        let tip = self.tip.as_ref().unwrap_or(&self.name);
        let icon = icon::icon(self.icon.clone());
        Button::icon(icon, self.name.clone(), Tip::text(tip.clone()))
            .on_press_maybe(self.press.get())
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for IconButton<Message> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        self.button().into()
    }
}

/// An icon that is on or off: a square a toggle high, in the muted accent
/// while it is on. It is fixed, and the same size on and off.
///
/// It has a name and a tip as an [`IconButton`] has. The name says what is on
/// while it is on, and is the same in both states: assistive technology is told
/// the state beside it.
///
/// **It does not turn itself**, as a [`Switch`](super::Switch) does not. A
/// press sends the message it was given, the application takes it, and the
/// next view says `on` with the other value.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{IconToggle, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Pin(bool),
/// }
///
/// fn pin<'a>(is_pinned: bool) -> Part<'a, Message> {
///     let pin = icon::from_name("pin-symbolic");
///     IconToggle::new(pin, "Pinned", is_pinned, Message::Pin(!is_pinned)).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct IconToggle<Message> {
    button: IconButton<Message>,
    on: bool,
}

impl<Message> IconToggle<Message> {
    /// A toggle that shows `icon`, is called `name`, is `on` and sends
    /// `message` when it is pressed.
    pub fn new(
        icon: impl Into<icon::Handle>,
        name: impl Into<String>,
        on: bool,
        message: Message,
    ) -> Self {
        Self {
            button: IconButton::new(icon, name, message),
            on,
        }
    }

    /// With `words` for its tip in place of its name ([`IconButton::tooltip`]).
    pub fn tooltip(mut self, words: impl Into<String>) -> Self {
        self.button = self.button.tooltip(words);
        self
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for IconToggle<Message> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        // The kit's button is a control high wherever it has the room. Here it
        // is given a toggle's room, and is as large as that.
        widget::container(self.button.button().selected(self.on))
            .width(toggle_height())
            .height(toggle_height())
            .into()
    }
}
