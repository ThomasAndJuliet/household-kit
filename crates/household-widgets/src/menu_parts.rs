// SPDX-License-Identifier: GPL-3.0-only

//! Composable building blocks for menu contents. State, including expansion and
//! whether an activation closes a popup, belongs to the application.

use crate::button::{Ink, Paint, State};
use crate::pressable::{Pressable, Said, Standing};
use crate::spacing::Kind;
use crate::surface::Corners;
use cosmic::iced::advanced::widget::Id;
use cosmic::iced::widget::{self, tooltip::Position};
use cosmic::iced::{Alignment, Background, Color, Length, Padding};
use cosmic::{Element, Theme};

/// A row's contour is part of its enclosing composition. The adjoining lower
/// corners follow the frame's inner contour, rather than adding another radius.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum RowContour {
    #[default]
    Rounded,
    OpenTitle,
    FrameBottom {
        inset: f32,
    },
}

impl RowContour {
    /// The corners of a row that is rounded all round
    pub(crate) const CORNERS: Corners = Corners::Small;

    /// The radii of the row's corners: top left, top right, bottom right,
    /// bottom left
    pub fn corners(self, theme: &Theme) -> [f32; 4] {
        let [tl, tr, br, bl] = Self::CORNERS.radius(theme);
        match self {
            Self::Rounded => [tl, tr, br, bl],
            Self::OpenTitle => [tl, tr, 0.0, 0.0],
            Self::FrameBottom { inset } => [tl, tr, (br - inset).max(0.0), (bl - inset).max(0.0)],
        }
    }

    pub fn radius(self, theme: &Theme) -> cosmic::iced::border::Radius {
        self.corners(theme).into()
    }

    pub fn target_border(self, theme: &cosmic::Theme) -> cosmic::iced::Border {
        cosmic::iced::Border {
            color: crate::look::dark_grey(theme),
            width: 1.0,
            radius: self.radius(theme),
        }
    }
}

/// What a row draws in `state`: a row of a menu ([`ActionRow`]), and any other
/// list's row that is to look as one. It is `selected` where it is the chosen
/// one of its options, and `open` where it is the title of a branch that is
/// open. Its wash and the keyboard's outline share its `contour`.
///
/// The style of its words is the caller's: a menu draws its selected and open
/// labels in the `InterfaceEmphasised` style.
pub fn row_paint(
    selected: bool,
    open: bool,
    contour: RowContour,
    state: State,
    theme: &Theme,
) -> Paint {
    let cosmic = theme.cosmic();
    let hover: Color = cosmic.icon_button.hover.into();
    let pressed: Color = cosmic.icon_button.pressed.into();
    let on: Color = cosmic.on_bg_color().into();
    let faded = |colour: Color| Color {
        a: colour.a * 0.5,
        ..colour
    };
    let washed = match state {
        State::Rest | State::Disabled => None,
        State::Hovered => Some(hover),
        State::Pressed => Some(pressed),
    };
    let (background, ink) = if state == State::Disabled {
        (selected.then(|| faded(hover)), faded(on))
    } else if open {
        let (fill, on_fill) = crate::muted_colours(theme);
        let fill = washed.map_or(fill, |wash| {
            crate::kept::flat(Background::Color(wash), fill)
        });
        (Some(fill), on_fill)
    } else if selected {
        // It is washed at rest as another row is under the pointer
        let wash = washed.unwrap_or(hover);
        (Some(wash), cosmic.accent_text_color().into())
    } else {
        (washed, on)
    };
    Paint {
        background,
        overlay: None,
        text: Ink::Colour(ink),
        icon: Ink::Colour(ink),
        border: None,
        corners: contour.corners(theme),
    }
}

/// What a Tertiary action in a menu's list draws (the More row): the shared
/// button's Tertiary paint ([`crate::button`]), its accent text and its wash on
/// hover and press, as every Tertiary washes (21 Nov 2026), in the row's
/// contour rather than the button's pill, as the wash and the row's keyboard
/// outline (rule 6a) share that contour. The label is drawn underlined and
/// emphasised by the caller
/// ([`TextStyle::underlined`](crate::text_style::TextStyle::underlined)).
pub fn tertiary_row_paint(contour: RowContour, state: State, theme: &Theme) -> Paint {
    Paint {
        corners: contour.corners(theme),
        ..crate::button::tertiary_paint(state, theme)
    }
}

/// A row that does something: a menu's, or an application's own in a panel of
/// the window's chain. It is a button of the kit's (`pressable.rs`) as wide as
/// its list, with the content the caller gives it, drawn by [`row_paint`].
///
/// **The keyboard.** A row is a stop also while it is disabled: a person comes
/// to it by the arrows, and is told there why it cannot be chosen
/// ([`reason`](Self::reason), and beside the row whatever card the caller
/// hangs from it). The row that has the focus acts on its own Enter and
/// Space. The arrows, Escape and Tab are the panel's, which is told of the row
/// by its [`id`](Self::id) ([`FocusTarget`](crate::popup::FocusTarget)).
///
/// ```
/// use household_widgets::menu_parts::ActionRow;
///
/// #[derive(Clone)]
/// enum Message {
///     Choose(usize),
/// }
///
/// fn row<'a>(n: usize, words: &'a str, chosen: bool) -> cosmic::Element<'a, Message> {
///     ActionRow::new(cosmic::widget::text(words))
///         .id(cosmic::widget::Id::new(format!("paper-{n}")))
///         .name(words)
///         .selected(chosen)
///         .on_press(Message::Choose(n))
///         .into()
/// }
/// # let _ = row(0, "Plain", true);
/// ```
pub struct ActionRow<'a, M> {
    content: Element<'a, M>,
    id: Option<Id>,
    look: RowLook,
    contour: RowContour,
    padding: Padding,
    on_press: Option<M>,
    said: Said,
}

/// Which paint a row has
#[derive(Clone, Copy)]
enum RowLook {
    /// [`row_paint`]
    Row { selected: bool, open: bool },
    /// [`tertiary_row_paint`]
    Tertiary,
}

impl<'a, M: Clone + 'a> ActionRow<'a, M> {
    /// A row of `content`, with the menu row's padding round it. It is
    /// disabled until it is told what a press does
    pub fn new(content: impl Into<Element<'a, M>>) -> Self {
        Self {
            content: content.into(),
            id: None,
            look: RowLook::Row {
                selected: false,
                open: false,
            },
            contour: RowContour::Rounded,
            padding: Kind::MenuRow.inset(),
            on_press: None,
            said: Said::default(),
        }
    }

    /// Its identity for the focus, which its panel's
    /// [`FocusTarget`](crate::popup::FocusTarget) names
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// What a press does, by the pointer, by a key or through assistive
    /// technology
    pub fn on_press(self, message: M) -> Self {
        self.on_press_maybe(Some(message))
    }

    /// As [`on_press`](Self::on_press), or disabled where there is nothing to do
    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }

    /// It is one of several to choose from, and the chosen one or not
    pub fn selected(self, selected: bool) -> Self {
        self.said_to_be(Standing::Chosen(selected))
            .drawn_as(selected, false)
    }

    /// It is the title of a branch that is open
    pub fn open(self) -> Self {
        self.drawn_as(false, true)
    }

    fn drawn_as(mut self, selected: bool, open: bool) -> Self {
        self.look = RowLook::Row { selected, open };
        self
    }

    /// It is a Tertiary action among the rows, as the one that shows the rest
    pub fn tertiary(mut self) -> Self {
        self.look = RowLook::Tertiary;
        self
    }

    /// Its corners, where it is not [`RowContour::Rounded`]
    pub fn contour(mut self, contour: RowContour) -> Self {
        self.contour = contour;
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Its name to assistive technology. Without one the words in its content
    /// name it
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.said.name = Some(name.into());
        self
    }

    /// Why it cannot be chosen, said to assistive technology while it cannot.
    /// A person who sees it is told by the card the caller hangs from it
    pub fn reason(mut self, reason: Option<String>) -> Self {
        self.said.reason = reason;
        self
    }

    /// Whether it is on, to assistive technology, where its look alone does not
    /// say it (a row with a tick)
    pub(crate) fn said_to_be(mut self, standing: Standing) -> Self {
        self.said.standing = standing;
        self
    }
}

impl<'a, M: Clone + 'a> From<ActionRow<'a, M>> for Element<'a, M> {
    fn from(row: ActionRow<'a, M>) -> Self {
        let (look, contour) = (row.look, row.contour);
        let button = Pressable::new(row.content, move |state, theme| match look {
            RowLook::Row { selected, open } => row_paint(selected, open, contour, state, theme),
            RowLook::Tertiary => tertiary_row_paint(contour, state, theme),
        })
        .padding(row.padding)
        .width(Length::Fill)
        .on_press_maybe(row.on_press)
        .always_a_stop()
        // An open folder's row has a look of its own ([`RowLook::Row`]), in which
        // it goes on answering the pointer
        .shown_as(|own, _| own)
        .said(row.said);
        match row.id {
            Some(id) => button.id(id).into(),
            None => button.into(),
        }
    }
}

/// The inset of an inline disclosure frame: its thickest border
pub fn frame_inset() -> f32 {
    crate::look::Look::normal().thickest_border(&cosmic::theme::active())
}

/// The accepted inline disclosure frame: one outer contour shared by its
/// title, with the normal focused text-box border around its contents.
///
/// The border is drawn inside the frame's edge and takes no layout room.
/// The frame's inset is measured from its outer edge and is its thickest
/// border ([`Look::thickest_border`](crate::look::Look::thickest_border),
/// 2 px), so the contents stand that far in and never meet the border; the
/// title, which shares the frame's contour, is given the same inset in its
/// own padding ([`frame_inset`]) so its label lines up with the rows' under it.
pub fn inline_group<'a, M: 'a>(title: Element<'a, M>, contents: Element<'a, M>) -> Element<'a, M> {
    let edge = frame_inset();
    let contents = widget::container(contents)
        .width(Length::Fill)
        .padding(cosmic::iced::Padding {
            top: 0.0,
            right: edge,
            bottom: edge,
            left: edge,
        });
    widget::container(widget::column(vec![title, contents.into()]).width(Length::Fill))
        .width(Length::Fill)
        .class(cosmic::theme::Container::custom(|theme| {
            widget::container::Style {
                border: crate::look::Look::normal().border(theme, crate::look::State::Focused),
                ..Default::default()
            }
        }))
        .into()
}

/// Leading columns reserved for every row in one menu or group. A `None`
/// omits the column for the whole group; an empty individual slot still uses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSlots {
    pub mark_width: Option<f32>,
    pub icon_width: Option<f32>,
    pub gap: f32,
}

impl Default for RowSlots {
    fn default() -> Self {
        Self {
            mark_width: None,
            icon_width: None,
            gap: Kind::MenuRow.gap(),
        }
    }
}

/// Construct the inside of a row. The label and trailing content share one
/// flexible cell, so shortcuts and arrows are aligned at the row's right edge
/// without imposing separate global label and trailing columns.
pub fn row_content<'a, M: 'a>(
    slots: RowSlots,
    mark: Option<Element<'a, M>>,
    icon: Option<Element<'a, M>>,
    label: Element<'a, M>,
    trailing: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut pieces: Vec<Element<'a, M>> = Vec::new();
    for (width, content) in [(slots.mark_width, mark), (slots.icon_width, icon)] {
        if let Some(width) = width {
            let content = content.unwrap_or_else(|| widget::Space::new().into());
            pieces.push(
                widget::container(content)
                    .width(Length::Fixed(width))
                    .into(),
            );
        }
    }
    // One flexible label allocation owns all remaining space. Adding another
    // Fill spacer here would split that offer when the label already fills it.
    let mut cell: Vec<Element<'a, M>> = vec![widget::container(label).width(Length::Fill).into()];
    if let Some(trailing) = trailing {
        cell.push(trailing);
    }
    pieces.push(
        widget::row(cell)
            .width(Length::Fill)
            .align_y(Alignment::Center)
            .spacing(slots.gap)
            .into(),
    );
    widget::row(pieces)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .spacing(slots.gap)
        .into()
}

/// An explicit tooltip decision for an actionable row, including a disabled
/// row's explanation. The tooltip is allowed to contain arbitrary widgets.
pub enum TooltipChoice<'a, M> {
    NoTooltip,
    Tooltip {
        content: crate::Tip<'a, M>,
        position: Position,
    },
}

/// Add an explicit tooltip decision to any row. The popup host forwards its
/// nested overlay. The tip is iced's overlay, and is not yet planned against
/// the popup host's available screen space.
pub fn with_tooltip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    tooltip: TooltipChoice<'a, M>,
) -> Element<'a, M> {
    match tooltip {
        TooltipChoice::NoTooltip => content.into(),
        TooltipChoice::Tooltip {
            content: tip,
            position,
        } => crate::tooltip_with(content, tip, position),
    }
}

/// Join arbitrary nonempty groups with caller-provided separators. The caller
/// controls card, list, separator, and row styling.
pub fn groups<'a, M: 'a>(
    groups: Vec<Vec<Element<'a, M>>>,
    mut separator: impl FnMut() -> Element<'a, M>,
) -> Element<'a, M> {
    let mut children = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !children.is_empty() {
            children.push(separator());
        }
        children.extend(group);
    }
    widget::column(children).width(Length::Fill).into()
}

/// Compose an expandable section from an arbitrary header and children. The
/// header's action updates app-owned `expanded` state; this function publishes
/// no message and makes no decision about closing an enclosing popup.
pub fn expandable<'a, M: 'a>(
    header: Element<'a, M>,
    expanded: bool,
    children: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut contents = vec![header];
    if expanded {
        contents.extend(children);
    }
    widget::column(contents).width(Length::Fill).into()
}
