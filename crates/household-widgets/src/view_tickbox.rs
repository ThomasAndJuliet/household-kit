// SPDX-License-Identifier: GPL-3.0-only

//! A tickbox: an independent option that is ticked or not, or a box above a
//! group that shows when only some of its boxes are ticked ([`Tickbox`]).
//!
//! One leaf to the engine, built on [`ticked_row`](crate::ticked_row) and
//! [`Pressable`](crate::pressable::Pressable) for every press, key, wash,
//! keyboard-target outline and assistive-technology role.

use super::{
    Beside, Leaf, Level, Mistake, On, Reason, SeenWithin, TipText, Value, Width, measures, unnamed,
};
use crate::pressable::{Said, Standing, Ticks};
use crate::spacing::SPACE_XXS;
use crate::ticked_row::{self, Mark};
use cosmic::Element;

/// A tickbox: off, on, or — only for a box above a group — some.
///
/// **It does not tick itself.** A press sends the message for the value it is
/// to have, the application takes it, and the next view says the new state.
/// Pressing "some" sends `true` (on).
///
/// **The third state ("some") comes only from [`above`](Self::above)**, which
/// counts the boxes under it. A single box takes a `bool` and cannot be half
/// ticked, and the box above cannot disagree with its group:
///
/// ```compile_fail,E0308
/// use household_widgets::view::Tickbox;
///
/// let box_ = Tickbox::new("Include hidden files", None, |on| on);
/// ```
///
/// **One that cannot be ticked says why** ([`disabled`](Self::disabled)):
///
/// ```compile_fail,E0061
/// use household_widgets::view::Tickbox;
///
/// let box_ = Tickbox::new("Include hidden files", false, |on| on).disabled();
/// ```
///
/// **Each box is a Tab stop** and is toggled by Space or Enter. In less room
/// the words wrap while the mark stays with the first line. The boxes under
/// an [`above`](Self::above) box stand in a column of [`Kind::Indented`](super::Kind::Indented).
///
/// ```
/// use household_widgets::view::{Kind, Part, Tickbox, column};
///
/// #[derive(Clone)]
/// enum Message {
///     Hidden(bool),
///     AllFolders(bool),
///     Folder(usize, bool),
/// }
///
/// fn options<'a>(hidden: bool, folders: &[(&str, bool)]) -> Part<'a, Message> {
///     let all = Tickbox::above(
///         "All folders",
///         folders.iter().map(|(_, on)| *on),
///         Message::AllFolders,
///     );
///     let each = column(
///         Kind::Indented,
///         folders.iter().enumerate().map(|(at, (name, on))| {
///             Tickbox::new(*name, *on, move |on| Message::Folder(at, on)).into()
///         }),
///     );
///     column(
///         Kind::RowList,
///         [
///             Tickbox::new("Include hidden files", hidden, Message::Hidden).into(),
///             all.into(),
///             each,
///         ],
///     )
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Tickbox<Message> {
    label: String,
    ticks: Ticks,
    press: On<Message>,
    reason: Reason,
}

impl<Message> Tickbox<Message> {
    /// A single tickbox that reads `label` and is `on`. A press sends what
    /// `message` makes of the value it is to have.
    pub fn new(label: impl Into<String>, on: bool, message: impl Fn(bool) -> Message) -> Self {
        Self::with_ticks(
            label.into(),
            if on { Ticks::On } else { Ticks::Off },
            message,
        )
    }

    /// A tickbox above a group whose boxes have the states `children`: off
    /// when none is ticked (or the group is empty), on when all are, and some
    /// otherwise. Pressing "some" sends `true`.
    pub fn above(
        label: impl Into<String>,
        children: impl IntoIterator<Item = bool>,
        message: impl Fn(bool) -> Message,
    ) -> Self {
        Self::with_ticks(label.into(), ticks_of(children), message)
    }

    fn with_ticks(label: String, ticks: Ticks, message: impl Fn(bool) -> Message) -> Self {
        let next = ticks != Ticks::On;
        Self {
            label,
            ticks,
            press: On::message(message(next)),
            reason: Reason::default(),
        }
    }

    /// It cannot be ticked now, for `reason`, which its tip says, after what
    /// the view says of it.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }
}

/// The state of a box above a group: none, some or all. An empty group is off.
fn ticks_of(children: impl IntoIterator<Item = bool>) -> Ticks {
    let mut any_on = false;
    let mut any_off = false;
    for on in children {
        if on {
            any_on = true;
        } else {
            any_off = true;
        }
        if any_on && any_off {
            return Ticks::Some;
        }
    }
    if any_on { Ticks::On } else { Ticks::Off }
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for Tickbox<Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        let enabled = !self.reason.disables();
        let press = self.press.get().filter(|_| enabled);
        ticked_row::row(
            self.label.clone(),
            None,
            Mark::Box(self.ticks),
            enabled,
            press,
            Said {
                name: Some(self.label.clone()),
                standing: Standing::Ticked(self.ticks),
                reason: beside.unsaid(self.reason.words()),
                ..Said::default()
            },
        )
        .into()
    }

    fn seen_within(&self, _: Level) -> SeenWithin {
        SeenWithin::sides(SPACE_XXS, SPACE_XXS)
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        let said = said.as_ref().and_then(TipText::words);
        Some(TipText::lines([said, self.reason.words()]))
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.label));
        mistakes.extend(self.reason.mistake());
        mistakes
    }

    fn width(&self) -> Width {
        Width::shrinks_to(measures::LABEL)
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::{boxes_in, named};
    use super::super::{IntoPart, Part, check, stages};
    use super::*;
    use crate::spacing::toggle_height;
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::advanced::mouse;
    use cosmic::iced::keyboard::{self, Key, key::Named};
    use cosmic::iced::{Event, Size};
    use std::time::Instant;

    // Plain: the state of the box above, with none, some and all; and with no boxes.
    #[test]
    fn the_box_above_counts_none_some_all_and_empty() {
        assert_eq!(ticks_of([]), Ticks::Off);
        assert_eq!(ticks_of([false]), Ticks::Off);
        assert_eq!(ticks_of([false, false, false]), Ticks::Off);
        assert_eq!(ticks_of([true, false]), Ticks::Some);
        assert_eq!(ticks_of([false, true, false]), Ticks::Some);
        assert_eq!(ticks_of([true]), Ticks::On);
        assert_eq!(ticks_of([true, true, true]), Ticks::On);

        // Pressing "some" sends true; pressing "off" sends true; pressing "on" sends false
        assert_eq!(
            Tickbox::above("All", [true, false], |on| on).press.get(),
            Some(true)
        );
        assert_eq!(
            Tickbox::above("All", [false, false], |on| on).press.get(),
            Some(true)
        );
        assert_eq!(Tickbox::above("All", [], |on| on).press.get(), Some(true));
        assert_eq!(
            Tickbox::above("All", [true, true], |on| on).press.get(),
            Some(false)
        );
    }

    #[test]
    fn the_tickbox_may_be_kept_by_value() {
        let renderer = renderer();
        for box_ in [
            Tickbox::new("Include hidden files", false, |on| on),
            Tickbox::new("Include hidden files", true, |on| on),
            Tickbox::above("All folders", [true, false], |on| on),
            Tickbox::new("Include hidden files", true, |on| on).disabled("Locked"),
        ] {
            assert_eq!(check::<bool, _>(&box_, &renderer), [], "{box_:?}");
        }
    }

    // One-line tickboxes are a toggle high; long words wrap in narrow room.
    #[test]
    fn one_line_is_a_toggle_high_and_long_words_wrap() {
        let short = Tickbox::new("Option", false, |on| on).named("box");
        let shown = named(&boxes_in(&short, 400.0, 200.0), "box");
        assert_eq!(shown.height, toggle_height());

        let long = Tickbox::new(
            "Include every hidden configuration file in nested folders",
            true,
            |on| on,
        )
        .named("box");
        let wide = named(&boxes_in(&long, 500.0, 200.0), "box");
        let narrow = named(&boxes_in(&long, 200.0, 200.0), "box");
        assert_eq!(wide.height, toggle_height());
        assert!(narrow.height > wide.height, "{wide:?} vs {narrow:?}");
    }

    // Clicking or pressing Space / Enter toggles; a disabled tickbox sends nothing.
    #[test]
    fn pointer_and_keys_toggle_and_disabled_does_nothing() {
        let view = |box_: Tickbox<bool>| -> Element<'static, bool> {
            stages(Vec::<Part<'static, bool>>::new(), box_.into_part()).into()
        };
        let room = Size::new(400.0, 100.0);

        // Pointer click on "some" sends true
        let mut window = Mounted::new(room);
        let some = || view(Tickbox::above("All folders", [true, false], |on| on));
        window.frame(&some, Instant::now());
        let sent = window.press(
            &some,
            cosmic::iced::Point::new(30.0, 13.0),
            mouse::Button::Left,
        );
        assert_eq!(sent, [true]);

        // Space and Enter with keyboard focus
        let mut window = Mounted::new(room);
        let on = || view(Tickbox::new("Include hidden files", true, |on| on));
        window.frame(&on, Instant::now());
        assert!(window.tab(&on, false).is_some());
        assert_eq!(window.key(&on, Named::Enter), [false]);
        let space = Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(" ".into()),
            modified_key: Key::Character(" ".into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: Some(" ".into()),
            repeat: false,
        });
        assert_eq!(window.send(&on, &[space]), [false]);

        // Disabled sends nothing
        let mut window = Mounted::new(room);
        let off = || view(Tickbox::new("Locked", false, |on| on).disabled("Read only"));
        window.frame(&off, Instant::now());
        assert!(
            window
                .press(
                    &off,
                    cosmic::iced::Point::new(30.0, 13.0),
                    mouse::Button::Left
                )
                .is_empty()
        );
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_hears_true_false_or_mixed() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::{Role, Toggled};

        let check_node = |box_: Tickbox<bool>| {
            let mut element: Element<'_, bool> =
                stages(Vec::<Part<'_, bool>>::new(), box_.into_part()).into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            let told = element.as_widget().a11y_nodes(
                Layout::new(&node),
                &tree,
                mouse::Cursor::Unavailable,
            );
            told.root()[0].node().clone()
        };

        let off = check_node(Tickbox::new("Hidden", false, |on| on));
        assert_eq!(off.role(), Role::CheckBox);
        assert_eq!(off.toggled(), Some(Toggled::False));
        assert_eq!(off.label(), Some("Hidden"));

        let on = check_node(Tickbox::new("Hidden", true, |on| on));
        assert_eq!(on.role(), Role::CheckBox);
        assert_eq!(on.toggled(), Some(Toggled::True));

        let mixed = check_node(Tickbox::above("All", [true, false], |on| on));
        assert_eq!(mixed.role(), Role::CheckBox);
        assert_eq!(mixed.toggled(), Some(Toggled::Mixed));
        assert_eq!(mixed.label(), Some("All"));

        let disabled = check_node(Tickbox::new("Hidden", true, |on| on).disabled("Read only"));
        assert!(disabled.is_disabled());
        assert_eq!(disabled.description(), Some("Read only"));
    }
}
