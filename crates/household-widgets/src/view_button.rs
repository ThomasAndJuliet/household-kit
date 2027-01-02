// SPDX-License-Identifier: GPL-3.0-only

//! The buttons as parts of a view: an action with its words
//! ([`ActionButton`]), an action that is an icon alone ([`IconButton`]), and
//! an icon that is on or off ([`IconToggle`]). Each is a value that draws
//! itself with the kit's one button (`crate::button`), which says how a button
//! looks and what it does. One leaf each to the engine.

use super::label::is_cut;
use super::{
    Beside, Icon, Leaf, Mark, Mistake, On, Reason, SeenWithin, TipText, Unmeasured, Value, unnamed,
};
use crate::Tip;
use crate::button::{Button, ButtonLook, action_icon, label_width};
use crate::layout::Level;
use crate::spacing::{control_height, toggle_height};
use crate::surface::Corners;
use cosmic::Element;
use cosmic::iced::Length;
use cosmic::iced::advanced::widget::Id;
use cosmic::widget::{self, icon, tooltip::Position};

/// Whether a button with this `icon` is that alone in `form`
pub(super) fn is_the_icon_alone(icon: Option<&Icon>, form: Level) -> bool {
    icon.is_some() && form >= Level::Strong
}

/// A button that says in words what a press of it does.
///
/// The five looks are the kit's ([`ButtonLook`]): the one main action of a
/// view, the actions beside it, one of little weight, one that cannot be
/// undone, and one of that kind kept out of the way.
///
/// **It is fixed**, never squeezed and never widened. **With an icon it has a
/// second, smaller form**, the icon alone in a square a control high. No view asks for that form: a stage at a lower level has
/// it ([`Part::at`](super::Part::at)), and the engine chooses the stage. A count
/// that its icon marks is cut into the icon before that ([`Icon`]).
///
/// **Its tip** is what the view says of it
/// ([`IntoPart::tooltip`](super::IntoPart::tooltip)), with the label on a line
/// before that where the label is not shown whole, what its icon says, and the
/// reason it cannot be pressed, where it cannot, on one after it.
///
/// **It is ready, not ready, or under way**, also where it is a dialog's action or an
/// answer to a request. One that is not ready says why, and there is no other way to
/// write it ([`disabled`](Self::disabled)):
///
/// ```compile_fail,E0061
/// use household_widgets::view::ActionButton;
///
/// let rename = ActionButton::primary("Rename", ()).disabled();
/// ```
///
/// One that was pressed and is not done says that it is
/// [`under_way`](Self::under_way).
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
    icon: Option<Icon>,
    /// A ▾ after the label: the press opens a menu
    /// ([`MenuButton`](super::MenuButton)).
    opens_a_menu: bool,
    press: On<Message>,
    /// Why it cannot be pressed now, where it cannot
    reason: Reason,
    /// It was pressed, and what it does is not done
    under_way: bool,
    /// What the keyboard's focus is given to it by, where a component does that
    id: Unmeasured<Option<Id>>,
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
            reason: Reason::default(),
            under_way: false,
            id: Unmeasured(None),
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

    /// With `icon` before the label, and alone in the smaller form. The label
    /// says what the button does, so the icon is a silent one unless it says more
    /// than that.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// With room for each of `labels`, the ones it has in its other states
    /// (Copy, then Copied): it is as wide as the widest whichever it shows.
    pub fn other_labels<L: Into<String>>(mut self, labels: impl IntoIterator<Item = L>) -> Self {
        self.other_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// It cannot be pressed now, for `reason`, which its tip says. The reason
    /// is a text, or an `Option` of one: with `None` nothing is in the way, and
    /// the button is as it was. Any text disables it, and one with nothing in it
    /// is a mistake ([`Reason`]).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// What it does is being done now, or is not. While it is, the busy mark
    /// stands in the place of the icon and of a count beside it, or of the label where
    /// there is no icon, and a press does nothing, so nothing is asked for twice. What
    /// the icon marks is told all the while. The button keeps its
    /// size, and the keyboard's focus where it has it; its tip says the label while
    /// the mark is in its place.
    ///
    /// ```
    /// use household_widgets::view::{ActionButton, Part};
    ///
    /// fn delete<'a>(is_deleting: bool) -> Part<'a, ()> {
    ///     ActionButton::destructive("Delete", ()).under_way(is_deleting).into()
    /// }
    /// ```
    pub fn under_way(mut self, under_way: bool) -> Self {
        self.under_way = under_way;
        self
    }

    /// Transforms the message this button sends, keeping its look, label,
    /// icon, disabled reason and under-way state.
    pub fn map<B>(self, f: impl FnOnce(Message) -> B) -> ActionButton<B> {
        ActionButton {
            look: self.look,
            label: self.label,
            other_labels: self.other_labels,
            icon: self.icon,
            opens_a_menu: self.opens_a_menu,
            press: self.press.map(f),
            reason: self.reason,
            under_way: self.under_way,
            id: self.id,
        }
    }

    /// The control that `id` is
    pub(super) fn known_as(mut self, id: Id) -> Self {
        self.id = Unmeasured(Some(id));
        self
    }

    /// The reply before a request card binds it to the request.
    pub(super) fn reply(&self) -> Option<Message>
    where
        Message: Clone,
    {
        self.press.get()
    }

    /// The words shown on the button.
    pub(super) fn label(&self) -> &str {
        &self.label
    }

    /// As the one main action, or the one that cannot be undone, if it is that
    pub(super) fn main(mut self) -> Self {
        self.look = match self.is_destructive() {
            true => ButtonLook::Destructive,
            false => ButtonLook::Primary,
        };
        self
    }

    /// Whether what it does cannot be undone
    pub(super) fn is_destructive(&self) -> bool {
        matches!(
            self.look,
            ButtonLook::Destructive | ButtonLook::TertiaryDestructive
        )
    }

    /// Whether it is ready: nothing is in the way, and it is not under way
    pub(super) fn can_be_pressed(&self) -> bool {
        !self.under_way && !self.reason.disables()
    }

    /// With a ▾ after the label, as its press opens a menu.
    pub(super) fn opening_a_menu(mut self) -> Self {
        self.opens_a_menu = true;
        self
    }

    /// Whether it is its icon alone in `form`
    fn is_the_icon_alone(&self, form: Level) -> bool {
        is_the_icon_alone(self.icon.as_ref(), form)
    }

    /// Whether its label is not shown whole in `form`, `width` wide
    fn hides_the_label(&self, form: Level, width: f32) -> bool {
        // The icon before it, as large as the letters of a button
        let icon = self.icon.as_ref();
        let icon = icon.map(|icon| icon.width(action_icon(self.look), form));
        let needs = label_width(self.look, &[&self.label], icon, self.opens_a_menu);
        let has_the_mark = self.under_way && self.icon.is_none();
        has_the_mark || self.is_the_icon_alone(form) || is_cut(needs, width)
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for ActionButton<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, form: Level, beside: &Beside) -> Element<'a, Message> {
        let press = self.press.get().filter(|_| self.can_be_pressed());
        let mut button = Button::new(self.look, self.label.clone())
            // As wide as its words, unless the view gives it more
            .width(Length::Fill)
            .under_way(self.under_way)
            .other_labels(self.other_labels.clone())
            .compact(self.is_the_icon_alone(form))
            .on_press_maybe(press)
            .reason(beside.unsaid(self.reason.words()));
        if let Some(id) = &self.id.0 {
            button = button.id(id.clone());
        }
        if let Some(icon) = &self.icon {
            button = button
                .leading(icon.draw(action_icon(self.look), form))
                .called(icon.names(&self.label));
        }
        if self.opens_a_menu {
            button = button.trailing_icon(icon::from_name("pan-down-symbolic"));
        }
        // Without the tip that a button by itself has while its label is cut:
        // this one's is said below
        let (button, _, _) = button.assemble();
        button
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        let label = self.hides_the_label(form, width);
        Some(TipText::lines([
            label.then_some(self.label.as_str()),
            self.icon.as_ref().and_then(Icon::says).as_deref(),
            said.as_ref().and_then(TipText::words),
            self.reason.words(),
        ]))
    }

    fn corners(&self) -> Option<Corners> {
        Some(crate::button::CORNERS)
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.label));
        mistakes.extend(self.reason.mistake());
        mistakes.extend(self.icon.as_ref().and_then(Icon::mistake));
        mistakes
    }

    fn seen_within(&self, form: Level) -> SeenWithin {
        let alone = self.is_the_icon_alone(form);
        self.look.seen_within(alone, control_height())
    }

    fn forms(&self) -> &'static [Level] {
        match &self.icon {
            Some(icon) if icon.forms().len() > 1 => &[Level::Preferred, Level::Mild, Level::Strong],
            Some(_) => &[Level::Preferred, Level::Strong],
            None => &[Level::Preferred],
        }
    }
}

/// A button that is an icon alone, in a square a control high. It is fixed.
///
/// It shows no word, so it has a name, which says what a press of it does:
/// assistive technology reads it, and it is the button's tip, unless the view
/// says something else of it ([`IntoPart::tooltip`](super::IntoPart::tooltip)).
/// Where the button cannot be pressed the tip says why, on a line after that.
/// What the icon marks ([`mark`](Self::mark)) is said with the name.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{IconButton, IntoPart, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Remove,
/// }
///
/// fn remove<'a>() -> Part<'a, Message> {
///     let bin = icon::from_name("edit-delete-symbolic");
///     IconButton::new(bin, "Remove", Message::Remove)
///         .tooltip("Remove the harbour from the list")
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct IconButton<Message> {
    /// Silent: the button's name says what it is
    icon: Icon,
    name: String,
    press: On<Message>,
    /// Why it cannot be pressed now, where it cannot
    reason: Reason,
    /// What the keyboard's focus is given to it by, where a component does that
    id: Unmeasured<Option<Id>>,
}

impl<Message> IconButton<Message> {
    /// A button that shows `icon`, is called `name` and sends `message` when
    /// it is pressed.
    pub fn new(icon: impl Into<icon::Handle>, name: impl Into<String>, message: Message) -> Self {
        Self::showing(Icon::silent(icon), name, message)
    }

    /// A button that shows `icon`, which may say more than the button's `name`.
    pub(super) fn showing(icon: Icon, name: impl Into<String>, message: Message) -> Self {
        Self {
            icon,
            name: name.into(),
            press: On::message(message),
            reason: Reason::default(),
            id: Unmeasured(None),
        }
    }

    /// The control that `id` is
    pub(super) fn known_as(mut self, id: Id) -> Self {
        self.id = Unmeasured(Some(id));
        self
    }

    /// With `mark` on its icon, or with none.
    pub fn mark(mut self, mark: impl Into<Option<Mark>>) -> Self {
        self.icon = self.icon.mark(mark);
        self
    }

    /// It cannot be pressed now, for `reason`, as an
    /// [`ActionButton`] ([`ActionButton::disabled`]).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// The kit's button that this is, where that stands `beside` it
    pub(super) fn button<'a>(&self, beside: &Beside) -> Button<'a, Message>
    where
        Message: Clone + 'a,
    {
        let press = self.press.get().filter(|_| !self.reason.disables());
        let look = ButtonLook::Icon;
        let button = Button::new(look, self.name.clone())
            // There is no room for a count beside it
            .leading(self.icon.draw(action_icon(look), Level::Strong))
            .called(self.icon.names(&self.name))
            .on_press_maybe(press)
            .reason(beside.unsaid(self.reason.words()));
        match &self.id.0 {
            Some(id) => button.id(id.clone()),
            None => button,
        }
    }

    /// It as a control in the box of another ([`TextEntry`](super::TextEntry)), as large as a
    /// toggle, so that its fill is inside the contour of that. It says its tip itself, as
    /// the view has one tip for each leaf
    pub(super) fn in_a_box<'a>(&self) -> Element<'a, Message>
    where
        Message: Clone + 'a,
    {
        let mut button = self.button(&Beside::default());
        if let Some(words) = self.says(None).words() {
            button = button.tooltip(Tip::text(words), Position::Bottom);
        }
        widget::container(button)
            .width(toggle_height())
            .height(toggle_height())
            .into()
    }

    /// Its tip, where the view `said` something or nothing
    fn says(&self, said: Option<&TipText>) -> TipText {
        let said = said.and_then(TipText::words);
        TipText::lines([
            said.or(Some(&self.name)),
            self.icon.says().as_deref(),
            self.reason.words(),
        ])
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for IconButton<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        self.button(beside).into()
    }

    fn seen_within(&self, _: Level) -> SeenWithin {
        ButtonLook::Icon.seen_within(true, control_height())
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        Some(self.says(said.as_ref()))
    }

    fn corners(&self) -> Option<Corners> {
        Some(crate::button::CORNERS)
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.name));
        mistakes.extend(self.reason.mistake());
        mistakes.extend(self.icon.mistake());
        mistakes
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
/// press sends the message for the value it is to have, the application takes
/// it, and the next view says `on` with that value.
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
///     IconToggle::new(pin, "Pinned", is_pinned, Message::Pin).into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct IconToggle<Message> {
    button: IconButton<Message>,
    on: bool,
}

impl<Message> IconToggle<Message> {
    /// A toggle that shows `icon`, is called `name` and is `on`. A press sends
    /// what `message` makes of the value it is to have.
    pub fn new(
        icon: impl Into<icon::Handle>,
        name: impl Into<String>,
        on: bool,
        message: impl Fn(bool) -> Message,
    ) -> Self {
        Self {
            button: IconButton::new(icon, name, message(!on)),
            on,
        }
    }

    /// It cannot be turned now, for `reason`, as an
    /// [`ActionButton`] ([`ActionButton::disabled`]).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.button = self.button.disabled(reason);
        self
    }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for IconToggle<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        // The kit's button is a control high wherever it has the room. Here it
        // is given a toggle's room, and is as large as that.
        let button = self.button.button(beside).selected(self.on);
        widget::container(button)
            .width(toggle_height())
            .height(toggle_height())
            .into()
    }

    /// The same on and off, so that nothing moves when it is pressed
    fn seen_within(&self, _: Level) -> SeenWithin {
        ButtonLook::Icon.seen_within(true, toggle_height())
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        Some(self.button.says(said.as_ref()))
    }

    fn corners(&self) -> Option<Corners> {
        Some(crate::button::CORNERS)
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        self.button.mistakes(beside)
    }
}
