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

/// A group title, optionally followed by a count and an action. With
/// [`folds`](Self::folds) the heading opens or closes the group.
///
/// ```
/// use household_widgets::view::{ActionButton, GroupHeading, Part, Tally};
///
/// let projects: Part<'_, _> = GroupHeading::new("Projects")
///     .tally(Tally::new(4))
///     .action(ActionButton::tertiary("Add", "add")).into();
/// let finished: Part<'_, _> = GroupHeading::new("Finished")
///     .tally(Tally::new(8).failed(1)).folds(false, "toggle").into();
/// ```
pub struct GroupHeading<'a, Message> {
    words: Cow<'a, str>,
    level: usize,
    small: bool,
    icon: Option<Icon>,
    tally: Option<Tally>,
    action: Option<Part<'a, Message>>,
    fold: Option<(bool, Message)>,
}

impl<'a, Message: 'a> GroupHeading<'a, Message> {
    /// A heading at level two, below the page's title.
    pub fn new(words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            words: words.into(),
            level: 2,
            small: false,
            icon: None,
            tally: None,
            action: None,
            fold: None,
        }
    }

    /// The heading's level for assistive technology, counting from one.
    pub fn level(mut self, level: usize) -> Self {
        self.level = level.max(1);
        self
    }

    /// A quiet divider where the rows themselves identify the group.
    pub fn small(mut self) -> Self {
        self.small = true;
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

    /// An independent control at the end, or below the words with less room.
    pub fn action(mut self, action: impl Into<Part<'a, Message>>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Pressing the heading asks the application to change `open`.
    pub fn folds(mut self, open: bool, message: Message) -> Self {
        self.fold = Some((open, message));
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
        let open = self.fold.as_ref().map(|(open, _)| *open);
        let look = |state: State, theme: &Theme| {
            row_paint(false, false, RowContour::Rounded, state, theme)
        };
        let press = match self.fold {
            Some((_, message)) => Pressed::new(label, message, look),
            None => Pressed::passive(label, look),
        }
        .standing(Standing::Heading {
            level: self.level,
            open,
        });

        let words = if self.small {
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
            let count = if self.small {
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
        let body = match self.action {
            None => heading(true),
            Some(action) => {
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
            None if self.small => padded(Kind::DenseRow.inset(), body),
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
    use cosmic::iced::Size;

    #[test]
    fn rows_and_headings_action_moves_below_and_failures_stay_whole() {
        let title = "Finished projects";
        let heading = GroupHeading::new(title)
            .tally(Tally::new(8).failed(1))
            .action(ActionButton::tertiary("Clear", ()));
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
}
