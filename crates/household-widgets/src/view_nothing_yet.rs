// SPDX-License-Identifier: GPL-3.0-only

//! One look for every empty place ([`NothingYet`]): a centred 32 px icon,
//! title, explanation and at most one action (section 7.4 of the widgets
//! design, rule U3).
//!
//! **Two stages are needed to drop the icon on short heights.** The icon hides
//! itself from [`Level::Mild`] on; because `own_root` chooses by width alone,
//! a caller whose height can shrink must place the block in two stages of its
//! enclosing view (`stages([part.clone().at(Level::Preferred)], part.at(Level::Mild))`).
//! Without a [`Level::Mild`] stage the icon is kept at every height.

use super::part::stacked;
use super::{
    ActionButton, Icon, IntoPart, Leaf, Level, Part, Text, TextStyle, Value, leaf, measures,
};
use crate::spacing::{SPACE_L, SPACE_XS, SPACE_XXS};
use cosmic::Element;
use cosmic::widget::icon;
use std::borrow::Cow;

/// An empty-state block: a centred picture, a title, an explanation and at
/// most one [`ActionButton`] (U3).
///
/// The picture hides itself from [`Level::Mild`] on, so it drops before any
/// words are lost or scrolled only when the caller puts the block in two
/// stages of its enclosing view ([`Level::Preferred`] and [`Level::Mild`]):
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{ActionButton, IntoPart, Level, NothingYet, Part, View, stages};
///
/// #[derive(Clone)]
/// enum Message {
///     AddMachine,
/// }
///
/// fn empty_machines<'a>() -> View<'a, Message> {
///     let block: Part<'a, Message> = NothingYet::new(
///         icon::from_name("computer-symbolic"),
///         "No machines yet",
///         "Add one to begin",
///     )
///     .action(ActionButton::primary("Add machine", Message::AddMachine))
///     .into_part();
///     stages([block.clone().at(Level::Preferred)], block.at(Level::Mild))
/// }
/// ```
#[derive(Clone, Debug)]
pub struct NothingYet<'a, Message> {
    icon: icon::Handle,
    title: Cow<'a, str>,
    words: Cow<'a, str>,
    action: Option<ActionButton<Message>>,
}

impl<'a, Message> NothingYet<'a, Message> {
    /// A centred empty state with `icon`, `title` and `words`.
    pub fn new(
        icon: impl Into<icon::Handle>,
        title: impl Into<Cow<'a, str>>,
        words: impl Into<Cow<'a, str>>,
    ) -> Self {
        Self {
            icon: icon.into(),
            title: title.into(),
            words: words.into(),
            action: None,
        }
    }

    /// With one action centred beneath the words (U3). Calling this again
    /// replaces the earlier action, so there is one at most.
    pub fn action(mut self, button: ActionButton<Message>) -> Self {
        self.action = Some(button);
        self
    }
}

/// Decorative 32 px (`SPACE_L`) picture for [`NothingYet`]: silent to
/// assistive technology because the title beside it says what is empty.
#[derive(Clone, Debug, Value)]
struct Picture(icon::Handle);

impl<'a, Message: 'a> Leaf<'a, Message> for Picture {
    fn view(&self, form: Level) -> Element<'a, Message> {
        Icon::silent(self.0.clone()).draw(SPACE_L as u16, form)
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for NothingYet<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let picture: Part<'a, Message> =
            leaf(Picture(self.icon)).hidden_from(Level::Mild).centred();
        let title: Part<'a, Message> = Text::new(TextStyle::PageTitle, self.title)
            .centred()
            .shrinks_to(measures::LABEL)
            .centred();
        let mut items = vec![picture, title];
        if !self.words.is_empty() {
            items.push(
                Text::new(TextStyle::Interface, self.words)
                    .centred()
                    .shrinks_to(measures::LABEL)
                    .centred(),
            );
        }
        let body = stacked(SPACE_XXS, items).grows();
        match self.action {
            None => body,
            Some(button) => stacked(SPACE_XS, [body, button.centred()]).grows(),
        }
    }
}

impl<'a, Message: Clone + 'a> From<NothingYet<'a, Message>> for Part<'a, Message> {
    fn from(nothing: NothingYet<'a, Message>) -> Self {
        nothing.into_part()
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::named;
    use super::super::{Kind, check, column, stages};
    use super::*;
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::{Point, Size, mouse};
    use std::time::Instant;

    fn sample_icon() -> icon::Handle {
        icon::from_svg_bytes(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="2" y="3" width="12" height="10" rx="2" fill="#000"/></svg>"##
                .as_slice(),
        )
        .symbolic(true)
    }

    #[test]
    fn the_nothing_yet_leaves_may_be_kept_by_value() {
        let renderer = renderer();
        assert_eq!(check::<(), _>(&Picture(sample_icon()), &renderer), []);
        let heading = Text::new(TextStyle::PageTitle, "No machines yet").centred();
        assert_eq!(check::<(), _>(&heading, &renderer), []);
    }

    // In tall room the picture, title and words all appear at the drawn 114 px
    // height; when height is too small for the picture, the view's stages drop
    // the icon (40 px shorter) before any words are lost or scrolled.
    #[test]
    fn the_icon_goes_before_the_words() {
        let build = || {
            NothingYet::<()>::new(
                sample_icon(),
                "No agents yet",
                "Agents and commands the conversation starts show here, and how they ended.",
            )
            .named("nothing-yet")
        };
        let part = build();
        let view = stages([part.clone().at(Level::Preferred)], part.at(Level::Mild));
        let renderer = renderer();

        // Tall room: stage 0 (Preferred), picture is present, total height is
        // 32 + 8 + 26 + 8 + 40 = 114 px (matches view-right-panel.spec).
        assert_eq!(view.problems(&renderer, Size::new(316.0, 200.0)), []);
        let tall = view.shown(&renderer, Size::new(316.0, 200.0));
        assert_eq!(tall.stage(), Some(0));
        assert!(!tall.scrolled());
        let tall_whole = named(&tall.boxes(), "nothing-yet");
        assert_eq!(tall_whole.width, 316.0);
        assert_eq!(tall_whole.height, 114.0);

        // Tight height (90 px: fits 74 px of words, too short for 114 px with
        // the 32 px icon + 8 px gap): stage 1 (Mild) drops the icon, keeps all
        // words and does not scroll.
        let short_room = Size::new(316.0, 90.0);
        assert_eq!(view.problems(&renderer, short_room), []);
        let short = view.shown(&renderer, short_room);
        assert_eq!(short.stage(), Some(1));
        assert!(!short.scrolled());
        let short_whole = named(&short.boxes(), "nothing-yet");
        assert_eq!(short_whole.height, 74.0);

        // Two unnamed NothingYet blocks in one column do not collide on names.
        let pair = column(
            Kind::GroupSeparate,
            [
                NothingYet::<()>::new(sample_icon(), "No agents yet", "Nothing here").into(),
                NothingYet::<()>::new(sample_icon(), "No projects yet", "Add a folder").into(),
            ],
        );
        let pair_view = stages(Vec::<Part<'_, ()>>::new(), pair);
        assert_eq!(pair_view.problems(&renderer, Size::new(320.0, 400.0)), []);
    }

    // Optional action sits centred beneath the words, replaces any earlier
    // action (at most one), and sends its message when pressed.
    #[test]
    fn optional_action_is_centred_and_pressable() {
        let make = || {
            NothingYet::new(sample_icon(), "No machines yet", "Add one to begin")
                .action(ActionButton::secondary("Ignored", 1_u8))
                .action(ActionButton::primary("Add machine", 2_u8))
                .named("nothing-yet")
        };
        let room = Size::new(320.0, 200.0);
        let view = stages(Vec::<Part<'_, u8>>::new(), make());
        let renderer = renderer();
        assert_eq!(view.problems(&renderer, room), []);

        let mounted_view =
            || -> Element<'static, u8> { stages(Vec::<Part<'static, u8>>::new(), make()).into() };
        let mut window = Mounted::new(room);
        window.frame(&mounted_view, Instant::now());
        window.tab(&mounted_view, false);
        let mut probe = crate::focus::FocusProbe::default();
        window.operate(&mounted_view, &mut probe);
        let action = probe.focused_bounds().expect("action button");
        assert!((action.x + action.width / 2.0 - 160.0).abs() <= 0.5);
        let sent = window.press(
            &mounted_view,
            Point::new(
                action.x + action.width / 2.0,
                action.y + action.height / 2.0,
            ),
            mouse::Button::Left,
        );
        assert_eq!(sent, [2]);
    }
}
