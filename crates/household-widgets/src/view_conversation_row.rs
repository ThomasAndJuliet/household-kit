// SPDX-License-Identifier: GPL-3.0-only

//! A conversation is a list row whose time makes room for its actions.

use super::{Row, RowInk, RowTip, Target, caption, right_aligned_line};
use crate::meaning;
use crate::pressable::RevealOnRow;
use crate::spacing::control_height;
use crate::text_style::OneLine;
use crate::view::icon::UntoldIcon;
use crate::view::part::{announced, at_least, line, row_text_block};
use crate::view::row_action::complete_menu;
use crate::view::{
    Extent, Figures, Icon, IntoPart, Kind, Part, RowAction, RowName, TextStyle, measures, own_root,
};
use cosmic::Element;
use cosmic::iced::Point;
use cosmic::iced::advanced::renderer;
use cosmic::widget::icon;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

/// A conversation that opens anywhere on the row outside its buttons.
/// The title has up to two lines and the last message up to three. Give
/// `when` a short relative time such as "5 min".
///
/// The time gives way to Pin and Archive on hover, focus or selection.
/// With less room it stands beside the place, and the actions stay in the
/// row's menu alone. A pinned conversation shows a pin in place of its icon.
///
/// ```
/// use household_widgets::view::{ConversationRow, Part};
///
/// let row: Part<'_, _> = ConversationRow::new("Garden plans", "2 h", "open")
///     .place("Allotment").message("The beans can go out in May.")
///     .pin(false, "pin").archive("archive").into();
/// ```
pub type ConversationRow<'a, Message> = Row<'a, Message, Conversation<'a, Message>>;

pub struct Conversation<'a, Message> {
    when: Cow<'a, str>,
    place: Option<Cow<'a, str>>,
    message: Option<Cow<'a, str>>,
    pin: Option<(bool, Message)>,
    archive: Option<Message>,
    archived: bool,
}

impl<'a, Message> ConversationRow<'a, Message> {
    /// A conversation called `title`, last active `when`.
    pub fn new(
        title: impl Into<Cow<'a, str>>,
        when: impl Into<Cow<'a, str>>,
        open: Message,
    ) -> Self {
        Self::with(
            RowName::new(title),
            Target::Opens(open),
            Conversation {
                when: when.into(),
                place: None,
                message: None,
                pin: None,
                archive: None,
                archived: false,
            },
        )
    }

    /// The location or tool, on a line under the title.
    pub fn place(mut self, place: impl Into<Cow<'a, str>>) -> Self {
        let place = place.into();
        self.contents.place = (!place.is_empty()).then_some(place);
        self
    }

    /// A preview of the last message below the location.
    pub fn message(mut self, message: impl Into<Cow<'a, str>>) -> Self {
        let message = message.into();
        self.contents.message = (!message.is_empty()).then_some(message);
        self
    }

    /// Offer Pin, or Unpin where already `pinned`. A pinned conversation
    /// shows a pin in place of its icon, with the icon's mark, and is called
    /// "Pinned" to assistive technology.
    pub fn pin(mut self, pinned: bool, message: Message) -> Self {
        self.contents.pin = Some((pinned, message));
        self
    }

    /// Offer Archive, or Unarchive on an archived conversation.
    pub fn archive(mut self, message: Message) -> Self {
        self.contents.archive = Some(message);
        self
    }

    /// Fade the conversation without disabling it.
    pub fn archived(mut self, archived: bool) -> Self {
        self.contents.archived = archived;
        self
    }
}

// The archive box in the panel. The desktop's mail archive is an envelope.
const ARCHIVE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill-rule="evenodd" d="M1 1h14v4H1zM2 6h12v9H2zM4 7v6h8V7zM6 8h4v2H6z"/></svg>"#;

impl<'a, Message: Clone + 'static> IntoPart<'a, Message> for ConversationRow<'a, Message> {
    fn into_part(mut self) -> Part<'a, Message> {
        let pin = self.contents.pin.take().map(|(pinned, message)| {
            let picture = icon::Handle::from(icon::from_name("pin-symbolic"));
            if pinned {
                let pin = Icon::new(picture.clone(), "Pinned");
                self.icon = Some(match self.icon.take() {
                    Some(icon) => icon.replaced_by(pin),
                    None => pin,
                });
            }
            RowAction::new(picture, if pinned { "Unpin" } else { "Pin" }, message)
        });
        let title = self.label();
        let c = &mut self.contents;
        let archived = c.archived;
        let faded = archived || self.reason.disables();
        let label = [
            Some(title.as_str()),
            c.place.as_deref(),
            Some(&*c.when),
            c.message.as_deref(),
            archived.then_some("Archived"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ");
        let archive = c.archive.take().map(|message| {
            RowAction::new(
                icon::from_svg_bytes(ARCHIVE).symbolic(true),
                if archived { "Unarchive" } else { "Archive" },
                message,
            )
        });
        let actions: Vec<_> = pin.into_iter().chain(archive).collect();
        let menu = complete_menu(self.menu.take(), None, &actions);
        let tip = Rc::new(RefCell::new(RowTip::default()));
        let time = Figures::new(c.when.clone()).into_part(true, faded);
        let end = if actions.is_empty() {
            time.clone()
        } else {
            time_or_controls(c.when.clone(), actions, self.selected, faded)
        };

        let arrangement = |narrow: bool| {
            let name = self
                .name
                .part(self.selected, 2, Some(Extent::characters(1)), &tip)
                .named("title");
            let mut lines = vec![name];
            let place = c
                .place
                .clone()
                .map(|words| caption(words, faded, true, 1, &tip));
            if narrow {
                let time = time.clone().named("time");
                lines.push(match place {
                    Some(place) => line(Kind::DenseRow, [place, time]),
                    None => right_aligned_line(time),
                });
            } else {
                lines.extend(place);
            }
            if let Some(message) = &c.message {
                lines.push(caption(message.clone(), faded, true, 3, &tip));
            }
            let icon = self.icon.clone().map(|icon| {
                let icon = UntoldIcon(icon).into_part();
                if faded {
                    in_the_ink_of_the_words(icon)
                } else {
                    icon
                }
            });
            let block = row_text_block(lines);
            // Even a short title in a narrow panel leaves the actions in
            // the menu. Reserve a label's reading width beside them.
            let block = if narrow {
                block
            } else {
                at_least(measures::LABEL.pixels(), control_height(), block)
            }
            .grows();
            let tail = (!narrow).then(|| end.clone().named("end"));
            line(Kind::DenseRow, icon.into_iter().chain([block]).chain(tail))
        };
        let content = own_root([arrangement(false)], arrangement(true));
        let ink = if archived {
            RowInk::Archived
        } else {
            RowInk::Conversation
        };
        self.finish(content, label, tip, menu, ink)
    }
}

/// The leading icon fades with the words, while the buttons, which an
/// archived conversation still has, keep the ink of icons that work.
fn in_the_ink_of_the_words<'a, Message: 'a>(icon: Part<'a, Message>) -> Part<'a, Message> {
    announced(icon, |icon| {
        meaning::inked(icon, |_, row| renderer::Style {
            icon_color: row.text_color,
            ..*row
        })
    })
}

/// The buttons set the size and keep their trees even while the time shows.
/// A wider time sets the minimum, so revealing either never moves the title.
fn time_or_controls<'a, Message: Clone + 'a>(
    when: Cow<'a, str>,
    actions: Vec<RowAction<Message>>,
    selected: bool,
    faded: bool,
) -> Part<'a, Message> {
    let width = TextStyle::Caption.width_of(&when);
    // The button boxes reach the edge. Align the time with the picture
    // inside the last button and with the time on the narrow detail line.
    let inset = Kind::DenseRow.inset().right;
    let least = width + inset;
    let buttons = actions.len() as f32 * control_height();
    let controls = line(Kind::Toolbar, actions.into_iter().map(RowAction::into_part));
    // Buttons narrower than the time end where it does. Others begin the
    // place themselves: the room round the first picture is then part of the
    // gap after the title, which space before it would add to.
    let controls = if buttons < least {
        right_aligned_line(controls)
    } else {
        controls
    };
    let slot = at_least(least, control_height(), controls).fixed();
    announced(slot, move |content| {
        let mut time = OneLine::default();
        time.set(TextStyle::Caption, &when, width);
        let controls = RevealOnRow::new(content, selected).at_rest(Box::new(
            move |renderer, theme, style, bounds, viewport| {
                if let Some(visible) = bounds.intersection(viewport) {
                    let at = Point::new(
                        bounds.x + bounds.width - inset - width,
                        bounds.center_y() - TextStyle::Caption.line() / 2.0,
                    );
                    let ink = if faded {
                        style.text_color
                    } else {
                        crate::look::dark_grey(theme)
                    };
                    time.draw(renderer, at, ink, visible);
                }
            },
        ));
        Element::new(controls)
    })
}
