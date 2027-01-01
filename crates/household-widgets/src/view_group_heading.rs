// SPDX-License-Identifier: GPL-3.0-only

//! A heading for a group of rows. The count belongs to the words, even
//! when the action needs its own line.

use super::icon::UntoldIcon;
use super::label::{Lines, TextTone};
use super::part::{line, padded, unconverted};
use super::pressed::{Pressed, pressed};
use super::{
    Extent, Icon, IntoPart, Kind, Part, Tally, TextStyle, chevron, column, frame, own_root,
};
use crate::layout;
use crate::menu_parts::{RowContour, row_paint};
use crate::pressable::{Standing, State};
use cosmic::Theme;
use std::borrow::Cow;

/// The title of a group of rows, optionally followed by a count. Its
/// constructor chooses what it is:
///
/// - [`GroupHeading::new`]: a title and nothing to press;
/// - [`GroupHeading::with_action`]: a title with a control of its own;
/// - [`GroupHeading::folds`]: a title that opens and closes the group;
/// - [`GroupHeading::divider`]: a quiet word between rows that already show
///   what the group is.
///
/// A small line that opens is a row, [`ListRow::expands`](super::ListRow::expands).
///
/// ```
/// use household_widgets::view::{ActionButton, GroupHeading, Part, Tally};
///
/// let projects: Part<'_, _> = GroupHeading::with_action(
///     "Projects", ActionButton::tertiary("Add", "add"),
/// ).tally(Tally::new(4)).into();
/// let finished: Part<'_, _> = GroupHeading::folds("Finished", false, "toggle")
///     .tally(Tally::new(8).failed(1)).into();
/// ```
pub struct GroupHeading<'a, Message> {
    words: Cow<'a, str>,
    level: usize,
    icon: Option<Icon>,
    tally: Option<Tally>,
    form: Form<'a, Message>,
}

enum Form<'a, Message> {
    Divider,
    Title,
    WithAction(Box<Part<'a, Message>>),
    Folds { open: bool, message: Message },
}

impl<'a, Message: 'a> GroupHeading<'a, Message> {
    /// A group title.
    pub fn new(words: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Form::Title, words)
    }

    /// A group title with an independent control at its end, or below the
    /// words with less room.
    pub fn with_action(
        words: impl Into<Cow<'a, str>>,
        action: impl Into<Part<'a, Message>>,
    ) -> Self {
        Self::of(Form::WithAction(Box::new(action.into())), words)
    }

    /// A group title that is pressed to open or close the group: `message`
    /// asks the application to change `open`.
    pub fn folds(words: impl Into<Cow<'a, str>>, open: bool, message: Message) -> Self {
        Self::of(Form::Folds { open, message }, words)
    }

    /// A quiet divider where the rows themselves identify the group.
    pub fn divider(words: impl Into<Cow<'a, str>>) -> Self {
        Self::of(Form::Divider, words)
    }

    fn of(form: Form<'a, Message>, words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            words: words.into(),
            // Below the page's title
            level: 2,
            icon: None,
            tally: None,
            form,
        }
    }

    /// The heading's level for assistive technology, counting from one. It
    /// is two unless given.
    pub fn level(mut self, level: usize) -> Self {
        self.level = level.max(1);
        self
    }

    /// A picture before the words, for example a project folder.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// How many items are in the group and how many failed.
    pub fn tally(mut self, tally: Tally) -> Self {
        self.tally = Some(tally);
        self
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for GroupHeading<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let mut label = match &self.icon {
            Some(icon) => icon.names(&self.words),
            None => self.words.to_string(),
        };
        if let Some(tally) = self.tally {
            label = format!("{label}, {}", tally.a11y_words());
        }
        let small = matches!(self.form, Form::Divider);
        let open = match &self.form {
            Form::Folds { open, .. } => Some(*open),
            Form::Divider | Form::Title | Form::WithAction(_) => None,
        };
        let look = |state: State, theme: &Theme| {
            row_paint(false, false, RowContour::Rounded, state, theme)
        };
        let press = match &self.form {
            Form::Folds { message, .. } => Pressed::new(label, message.clone(), look),
            Form::Divider | Form::Title | Form::WithAction(_) => Pressed::passive(label, look),
        }
        .standing(Standing::Heading {
            level: self.level,
            open,
        });

        let words = if small {
            Lines::new(self.words, TextStyle::Caption).tone(TextTone::Muted)
        } else {
            Lines::new(self.words, TextStyle::PageTitle)
        }
        .untold();
        let indent = if self.icon.is_some() {
            Kind::Indented
        } else {
            Kind::RowList
        };
        let icon = self.icon.map(|icon| {
            let tip = icon.says();
            UntoldIcon(icon)
                .into_part()
                .telling(move |_| tip.clone().map(Into::into))
        });
        let count = self.tally.map(|tally| {
            let count = if small {
                tally.into_part(false)
            } else {
                tally.beside_heading()
            };
            count.named("tally")
        });
        let arrow = open.map(|open| UntoldIcon(Icon::silent(chevron(open))).into_part());
        let heading = |cut: bool| {
            let text = if cut {
                words.clone().shrinks_to(Extent::characters(1))
            } else {
                words.clone().fixed()
            };
            let parts = icon
                .clone()
                .into_iter()
                .chain([text.named("words")])
                .chain(count.clone());
            let title = line(Kind::DenseRow, parts);
            // Any spare room follows the count, never the title alone.
            let space = unconverted(layout::spacer(0.0)).grows();
            let text = line(Kind::Toolbar, [title, space]);
            match &arrow {
                Some(arrow) => line(Kind::DenseRow, [text, arrow.clone()]),
                None => pressed(text, Kind::RowList, press.clone()),
            }
        };
        let body = match self.form {
            Form::Divider | Form::Title | Form::Folds { .. } => heading(true),
            Form::WithAction(action) => {
                let action = action.named_if_not("action");
                own_root(
                    [line(
                        Kind::DenseRow,
                        [heading(false), frame(Kind::RowList, action.clone())],
                    )],
                    column(Kind::RowList, [heading(true), frame(indent, action)]),
                )
            }
        };
        // Only a folding heading has a painted edge around the whole
        // group. Otherwise the button's box can reach into the panel's
        // margin, keeping its word in line with the heading.
        match open {
            Some(_) => pressed(body, Kind::DenseRow, press),
            None if small => padded(Kind::DenseRow.inset(), body),
            None => frame(Kind::DenseRow, body),
        }
        .grows()
    }
}

impl<'a, Message: Clone + 'a> From<GroupHeading<'a, Message>> for Part<'a, Message> {
    fn from(heading: GroupHeading<'a, Message>) -> Self {
        heading.into_part()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;
    use crate::view::part_tests::named;
    use crate::view::{ActionButton, stages};
    use crate::window::fixture::Mounted;
    use cosmic::Element;
    use cosmic::iced::{Point, Size, mouse};

    #[test]
    fn rows_and_headings_action_moves_below_and_failures_stay_whole() {
        let title = "Finished projects";
        let heading = GroupHeading::with_action(title, ActionButton::tertiary("Clear", ()))
            .tally(Tally::new(8).failed(1));
        let view = stages(Vec::<Part<'_, ()>>::new(), heading.named("group"));
        let boxes = |width| {
            let room = Size::new(width, 120.0);
            assert_eq!(view.problems(&renderer(), room), []);
            view.shown(&renderer(), room).boxes()
        };
        let wide = boxes(400.0);
        let narrow = boxes(192.0);
        let words = named(&wide, "group/words");
        let tally = named(&wide, "group/tally");
        let action = named(&wide, "group/action");
        assert_eq!(words.center_y(), action.center_y());
        assert_eq!(tally.x, words.x + words.width + Kind::DenseRow.gap());
        let cut = named(&narrow, "group/words");
        let kept = named(&narrow, "group/tally");
        assert!(cut.width < words.width);
        assert!(named(&narrow, "group/action").y >= cut.y + cut.height);
        assert_eq!(kept.size(), tally.size());
        assert!(kept.x + kept.width <= 192.0);
        assert!(kept.width >= TextStyle::Caption.width_of("1 failed"));
    }

    #[test]
    fn rows_and_headings_press_on_a_folding_heading_folds() {
        let view = || -> Element<'static, &'static str> {
            let heading = GroupHeading::folds("Finished", false, "fold");
            stages(Vec::<Part<'_, _>>::new(), heading.into_part()).into()
        };
        let mut window = Mounted::new(Size::new(320.0, 60.0));
        // Between the words and the chevron: the whole line is pressed.
        let pressed = window.press(&view, Point::new(200.0, 16.0), mouse::Button::Left);
        assert_eq!(pressed, ["fold"]);
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn rows_and_headings_heading_tells_its_level_and_whether_it_is_open() {
        use crate::view::part_tests::told;
        use iced_accessibility::accesskit::Role;
        let heard = [
            GroupHeading::new("Finished"),
            GroupHeading::divider("Finished").level(3),
            GroupHeading::folds("Finished", false, ()),
            GroupHeading::folds("Finished", true, ()),
        ]
        .map(|heading| {
            let nodes = told(&heading.into(), Size::new(320.0, 60.0));
            let said = nodes.iter().find(|node| node.label() == Some("Finished"));
            said.map(|node| (node.role(), node.level(), node.is_expanded()))
        });
        let heading = |level, open| Some((Role::Heading, Some(level), open));
        assert_eq!(
            heard,
            [
                heading(2, None),
                heading(3, None),
                heading(2, Some(false)),
                heading(2, Some(true)),
            ]
        );
    }
}
