// SPDX-License-Identifier: GPL-3.0-only

//! A standard list row ([`ListRow`]): interactive or read-only rows for panels
//! and content lists (section 5.5 of the widgets design).
//!
//! A row's constructor chooses what a press does:
//!
//! - [`ListRow::opens`] — the whole row is pressed (conversations, files,
//!   machines);
//! - [`ListRow::starts`] — the icon and name alone are pressed (a track);
//! - [`ListRow::expands`] — the whole row is pressed, with a disclosure
//!   chevron at its end ("Finished");
//! - [`ListRow::shows`] — read-only, no plain press.
//!
//! Each takes `.selects(..)` for Ctrl+click ([`RowSelect::Toggle`]) and
//! Shift+click ([`RowSelect::Range`]) on the whole row, and builds a complete
//! menu from `.menu(..)`, its [`RowToggle`] and its [`RowAction`] buttons
//! (M2, M3).
//!
//! Built on [`Kind::DenseRow`] (inset 0 above/below, 8 px at sides, least
//! height [`control_height`](crate::spacing::control_height)) with the shared
//! row text block (`view_part::row_text_block`: 4 px above and below, 0 gap
//! between lines): one-line rows are 32 px with any toggle or button, name +
//! detail is 46 px, and a two-line name + detail is 66 px.

#[path = "view_conversation_row.rs"]
mod conversation;
pub use conversation::ConversationRow;

use super::figures::{Figures, Outcome, Tally, outcome_part};
use super::icon::UntoldIcon;
use super::label::{Lines, TextTone};
use super::part::{line, line_top_aligned, row_text_block, unconverted};
use super::pressed::{Pressed, pressed, reveal_on_row};
use super::row_action::{RowAction, RowToggle, complete_menu};
use super::{
    Extent, Icon, IntoPart, Kind, Menu, MenuButton, Part, Reason, RowSelect, TextStyle, TipText,
    chevron, own_root,
};
use crate::layout;
use crate::menu_parts::{RowContour, row_paint};
use crate::pressable::{Ink, Paint, Standing, State};
use cosmic::Theme;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

/// A row's primary text: interface text (regular at rest, semibold when
/// selected, always measured as semibold so selecting never shifts width or
/// line count) or monospace code ([`RowName::code`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowName<'a> {
    text: Cow<'a, str>,
    code: bool,
}

impl<'a> RowName<'a> {
    /// Regular interface text (semibold when selected, semibold size reserved).
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            code: false,
        }
    }

    /// Monospace text for code, paths or identifiers.
    pub fn code(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            code: true,
        }
    }

    fn measured_style(&self) -> TextStyle {
        if self.code {
            TextStyle::Monospace
        } else {
            TextStyle::InterfaceEmphasised
        }
    }

    fn into_lines(self, selected: bool, max_lines: u16) -> Lines<'a> {
        let measured_as = self.measured_style();
        let style = if self.code {
            TextStyle::Monospace
        } else if selected {
            TextStyle::InterfaceEmphasised
        } else {
            TextStyle::Interface
        };
        Lines::new(self.text, style)
            .measured_as(measured_as)
            .max_lines(max_lines)
            .untold()
            .no_tip()
    }

    fn part<Message: 'a>(
        &self,
        selected: bool,
        max_lines: u16,
        floor: Option<Extent<super::Wide>>,
        row_tip: &Rc<RefCell<RowTip>>,
    ) -> Part<'a, Message> {
        let name_style = self.measured_style();
        let name_text = self.text.to_string();
        let name_tip_slot = Rc::clone(row_tip);
        let name_leaf = self.clone().into_lines(selected, max_lines);
        let name_part: Part<'a, Message> = if let Some(floor) = floor {
            name_leaf.shrinks_to(floor).grows()
        } else {
            name_leaf.fixed()
        };
        name_part.telling_in(move |_, width, _| {
            if name_style.is_cut_in(&name_text, width, max_lines) {
                name_tip_slot.borrow_mut().cut_name = Some(name_text.clone());
            }
            None
        })
    }
}

impl<'a> From<&'a str> for RowName<'a> {
    fn from(text: &'a str) -> Self {
        Self::new(text)
    }
}

impl From<String> for RowName<'_> {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl<'a> From<Cow<'a, str>> for RowName<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::new(text)
    }
}

/// Secondary text for a [`ListRow`]: plain caption words, a two-part detail
/// joined by a middle dot (`RowDetail::of_two("CPU 97 % · Memory 53 %", "2 CI jobs")`)
/// whose second part wraps underneath when width is tight, or an [`Outcome`]
/// with a meaning icon and tone.
///
/// An [`Outcome`] cannot be given a second part:
///
/// ```compile_fail,E0599
/// use household_widgets::view::{Outcome, RowDetail};
///
/// let _ = RowDetail::from(Outcome::success("Done")).then("2 CI jobs");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowDetail<'a>(DetailKind<'a>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum DetailKind<'a> {
    Plain {
        first: Cow<'a, str>,
        second: Option<Cow<'a, str>>,
    },
    Outcome(Outcome<'a>),
}

impl<'a> RowDetail<'a> {
    /// A plain caption detail line.
    pub fn new(first: impl Into<Cow<'a, str>>) -> Self {
        Self(DetailKind::Plain {
            first: first.into(),
            second: None,
        })
    }

    /// A two-part plain caption detail shown beside one another with `" · "`
    /// between them where there is room, and on a second detail line beneath
    /// the first when there is not.
    pub fn of_two(first: impl Into<Cow<'a, str>>, second: impl Into<Cow<'a, str>>) -> Self {
        let first = first.into();
        let second = second.into();
        let second = (!second.is_empty()).then_some(second);
        Self(DetailKind::Plain { first, second })
    }

    /// Whether this is a plain detail with no text in either part. A blank
    /// [`Outcome`] is kept so [`View::problems`](super::View::problems)
    /// reports [`Mistake::StatusWithNoWords`](super::Mistake::StatusWithNoWords).
    fn is_empty_plain(&self) -> bool {
        match &self.0 {
            DetailKind::Plain { first, second } => {
                first.is_empty() && second.as_ref().is_none_or(|s| s.is_empty())
            }
            DetailKind::Outcome(_) => false,
        }
    }

    fn has_two_parts(&self) -> bool {
        matches!(
            &self.0,
            DetailKind::Plain {
                second: Some(_),
                ..
            }
        )
    }

    fn a11y_words(&self) -> String {
        match &self.0 {
            DetailKind::Plain {
                first,
                second: Some(second),
            } => format!("{first}, {second}"),
            DetailKind::Plain {
                first,
                second: None,
            } => first.to_string(),
            DetailKind::Outcome(outcome) => outcome.a11y_words(),
        }
    }
}

impl<'a> From<&'a str> for RowDetail<'a> {
    fn from(text: &'a str) -> Self {
        Self::new(text)
    }
}

impl From<String> for RowDetail<'_> {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl<'a> From<Cow<'a, str>> for RowDetail<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::new(text)
    }
}

impl<'a> From<Outcome<'a>> for RowDetail<'a> {
    fn from(outcome: Outcome<'a>) -> Self {
        Self(DetailKind::Outcome(outcome))
    }
}

/// The trailing value of a [`ListRow`]: a short string, two-line [`Figures`],
/// or a [`Tally`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowValue<'a> {
    /// One or two short right-aligned figures (plain string is one figure).
    Figures(Figures<'a>),
    /// A count with an optional failure count (`"1 failed  8"`).
    Tally(Tally),
}

impl<'a> RowValue<'a> {
    fn lower_words(&self) -> Option<&str> {
        match self {
            Self::Figures(figures) => figures.lower_words(),
            Self::Tally(_) => None,
        }
    }

    fn is_two_lines(&self) -> bool {
        self.lower_words().is_some()
    }

    fn a11y_words(&self) -> String {
        match self {
            Self::Figures(figures) => figures.a11y_words(),
            Self::Tally(tally) => tally.a11y_words(),
        }
    }

    fn into_part<Message: 'a>(self, single_line: bool, disabled: bool) -> Part<'a, Message> {
        match self {
            Self::Figures(figures) => figures.into_part(single_line, disabled),
            Self::Tally(tally) => tally.into_part(disabled),
        }
    }
}

impl<'a> From<&'a str> for RowValue<'a> {
    fn from(text: &'a str) -> Self {
        Self::Figures(Figures::new(text))
    }
}

impl From<String> for RowValue<'_> {
    fn from(text: String) -> Self {
        Self::Figures(Figures::new(text))
    }
}

impl<'a> From<Cow<'a, str>> for RowValue<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::Figures(Figures::new(text))
    }
}

impl<'a> From<Figures<'a>> for RowValue<'a> {
    fn from(figures: Figures<'a>) -> Self {
        Self::Figures(figures)
    }
}

impl From<Tally> for RowValue<'_> {
    fn from(tally: Tally) -> Self {
        Self::Tally(tally)
    }
}

/// What pressing the row does, settled by the constructor.
enum Target<Message> {
    Opens(Message),
    Starts(Message),
    Expands { open: bool, message: Message },
    Shows,
}

type SelectFn<'a, Message> = Rc<dyn Fn(RowSelect) -> Message + 'a>;

/// The parts common to a list row and a conversation, including the target
/// that owns the press, focus, menu and tooltip.
pub struct Row<'a, Message, Contents> {
    name: RowName<'a>,
    target: Target<Message>,
    icon: Option<Icon>,
    menu: Option<Menu<Message>>,
    selects: Option<SelectFn<'a, Message>>,
    selected: bool,
    reason: Reason,
    contents: Contents,
}

/// A standard list row for panels and content lists.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::{
///     Icon, IntoPart, ListRow, Menu, MenuItem, Part, RowAction, RowDetail, RowToggle,
/// };
///
/// #[derive(Clone)]
/// enum Message {
///     Open,
///     Star,
///     Terminal,
///     Remove,
///     Edit,
/// }
///
/// fn machine_row<'a>(starred: bool) -> Part<'a, Message> {
///     ListRow::opens("elm", Message::Open)
///         .icon(Icon::silent(icon::from_name("computer-symbolic")))
///         .detail(RowDetail::of_two("CPU 97 % · Memory 53 %", "2 CI jobs"))
///         .detail_under()
///         .toggle(RowToggle::new(
///             icon::from_name("starred-symbolic"),
///             "Favourite",
///             starred,
///             ["Add to favourites", "Remove from favourites"],
///             Message::Star,
///         ))
///         .button(RowAction::new(
///             icon::from_name("utilities-terminal-symbolic"),
///             "Open a terminal",
///             Message::Terminal,
///         ))
///         .button(RowAction::destructive(
///             icon::from_name("edit-delete-symbolic"),
///             "Remove",
///             Message::Remove,
///         ))
///         .menu(Menu::new().item(MenuItem::new("Edit", Message::Edit)))
///         .named("machine-elm")
/// }
/// ```
pub type ListRow<'a, Message> = Row<'a, Message, Standard<'a, Message>>;

pub struct Standard<'a, Message> {
    detail: Option<RowDetail<'a>>,
    detail_under: bool,
    name_lines: u16,
    value: Option<RowValue<'a>>,
    toggle: Option<RowToggle<Message>>,
    actions: Vec<RowAction<Message>>,
    more: bool,
}

impl<'a, Message, Contents> Row<'a, Message, Contents> {
    fn with(name: RowName<'a>, target: Target<Message>, contents: Contents) -> Self {
        Self {
            name,
            target,
            icon: None,
            menu: None,
            selects: None,
            selected: false,
            reason: Reason::default(),
            contents,
        }
    }

    /// Leading icon at letter size beside the row’s name.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The application's own menu items for this row. Any toggle and buttons
    /// on the row are appended automatically after these items, with
    /// destructive actions last and set apart (M2, M3).
    pub fn menu(mut self, menu: Menu<Message>) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Enables Ctrl+click ([`RowSelect::Toggle`]) and Shift+click
    /// ([`RowSelect::Range`]) on the whole row.
    pub fn selects(mut self, on_select: impl Fn(RowSelect) -> Message + 'a) -> Self {
        self.selects = Some(Rc::new(on_select));
        self
    }

    /// Whether this row is currently selected (accent ink, semibold name and
    /// selected wash; never changes the row's width or height).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The row cannot be pressed now, for `reason`, which its tooltip says.
    /// Any controls inside the row keep their own enabled state.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    fn label(&self) -> String {
        match &self.icon {
            Some(icon) => icon.names(&self.name.text),
            None => self.name.text.to_string(),
        }
    }
}

impl<'a, Message> ListRow<'a, Message> {
    fn standard(name: impl Into<RowName<'a>>, target: Target<Message>) -> Self {
        Self::with(
            name.into(),
            target,
            Standard {
                detail: None,
                detail_under: false,
                name_lines: 1,
                value: None,
                toggle: None,
                actions: Vec::new(),
                more: false,
            },
        )
    }

    /// A row whose whole width opens or activates the item (conversations,
    /// files, machines; R1).
    pub fn opens(name: impl Into<RowName<'a>>, message: Message) -> Self {
        Self::standard(name, Target::Opens(message))
    }

    /// A row where only the leading icon and name start the item (tracks; R1).
    pub fn starts(name: impl Into<RowName<'a>>, message: Message) -> Self {
        Self::standard(name, Target::Starts(message))
    }

    /// A disclosure row whose whole width toggles `open`, with a chevron at
    /// its end ("Finished", collections in Settings).
    pub fn expands(name: impl Into<RowName<'a>>, open: bool, message: Message) -> Self {
        Self::standard(name, Target::Expands { open, message })
    }

    /// A read-only row whose plain press does nothing (its controls and
    /// Ctrl/Shift selection, if given, still work).
    pub fn shows(name: impl Into<RowName<'a>>) -> Self {
        Self::standard(name, Target::Shows)
    }

    /// Secondary detail text, two-part detail, or [`Outcome`].
    pub fn detail(mut self, detail: impl Into<RowDetail<'a>>) -> Self {
        let detail = detail.into();
        self.contents.detail = (!detail.is_empty_plain()).then_some(detail);
        self
    }

    /// Places the detail under the name in stage 1 as well as stage 2.
    pub fn detail_under(mut self) -> Self {
        self.contents.detail_under = true;
        self
    }

    /// Maximum number of lines the name may wrap to before ellipsizing
    /// (default 1; pass 2 for agent rows).
    pub fn name_lines(mut self, lines: u16) -> Self {
        self.contents.name_lines = lines.max(1);
        self
    }

    /// Trailing value: a short string, two-line [`Figures`], or a [`Tally`].
    pub fn value(mut self, value: impl Into<RowValue<'a>>) -> Self {
        self.contents.value = Some(value.into());
        self
    }

    /// A toggle at the end of the row (before value and buttons). On shows
    /// always; off keeps its room and reveals on hover or focus in the row.
    pub fn toggle(mut self, toggle: RowToggle<Message>) -> Self {
        self.contents.toggle = Some(toggle);
        self
    }

    /// Appends a button at the end of the row and mirrors it into the row's
    /// complete menu (M2, M3).
    pub fn button(mut self, action: RowAction<Message>) -> Self {
        self.contents.actions.push(action);
        self
    }

    /// Adds a trailing ⋮ [`MenuButton::more`] that opens the row's own menu.
    pub fn more(mut self) -> Self {
        self.contents.more = true;
        self
    }

    fn a11y_label(&self) -> String {
        let mut parts = vec![self.label()];
        if let Some(detail) = &self.contents.detail {
            parts.push(detail.a11y_words());
        }
        if let Some(value) = &self.contents.value {
            parts.push(value.a11y_words());
        }
        parts.join(", ")
    }
}

/// Pieces collected from whichever stage rendered inside a [`ListRow`] so the
/// row presents one unified tooltip (cut text, dropped lower figure, icon
/// words, application tooltip, disabled reason — reason last).
#[derive(Default)]
struct RowTip {
    cut_name: Option<String>,
    cut_detail: Vec<String>,
    dropped_lower: Option<String>,
}

/// Renders a plain caption detail line, muted when enabled and inheriting the
/// row's faded ink when disabled, recording cut text into `row_tip`.
fn caption<'a, Message: 'a>(
    text: Cow<'a, str>,
    disabled: bool,
    shrinks: bool,
    lines: u16,
    row_tip: &Rc<RefCell<RowTip>>,
) -> Part<'a, Message> {
    let tone = if disabled {
        TextTone::Inherit
    } else {
        TextTone::Muted
    };
    let tip_text = text.to_string();
    let tip_slot = Rc::clone(row_tip);
    let part: Part<'a, Message> = Lines::new(text, TextStyle::Caption)
        .max_lines(lines)
        .tone(tone)
        .untold()
        .no_tip()
        .into();
    let part = part.telling_in(move |_, width, _| {
        if TextStyle::Caption.is_cut_in(&tip_text, width, lines) {
            tip_slot.borrow_mut().cut_detail.push(tip_text.clone());
        }
        None
    });
    if shrinks {
        part.shrinks_to(Extent::characters(1)).grows()
    } else {
        part
    }
}

/// Renders a single detail part (either one plain line or an [`Outcome`]),
/// recording cut text into `row_tip`.
fn detail_part<'a, Message: 'a>(
    detail: &RowDetail<'a>,
    combined_two_part: bool,
    disabled: bool,
    shrinks: bool,
    row_tip: &Rc<RefCell<RowTip>>,
) -> Part<'a, Message> {
    match &detail.0 {
        DetailKind::Plain {
            first,
            second: Some(second),
        } if combined_two_part => caption(
            Cow::Owned(format!("{first} · {second}")),
            disabled,
            shrinks,
            1,
            row_tip,
        ),
        DetailKind::Plain { first, .. } => caption(first.clone(), disabled, shrinks, 1, row_tip),
        DetailKind::Outcome(outcome) => {
            let outcome_for_tip = outcome.clone();
            let tip_slot = Rc::clone(row_tip);
            outcome_part(outcome.clone(), disabled, shrinks).telling_in(move |level, width, _| {
                if !outcome_for_tip.is_blank() && outcome_for_tip.is_cut_in(level, width) {
                    tip_slot
                        .borrow_mut()
                        .cut_detail
                        .push(outcome_for_tip.words().to_owned());
                }
                None
            })
        }
    }
}

/// A right-aligned single-line value on a line of its own when a row has no
/// detail in Stage 2 (bottom row of `standard-rows.png`).
fn right_aligned_line<'a, Message: 'a>(part: Part<'a, Message>) -> Part<'a, Message> {
    let spacer = unconverted(layout::spacer(0.0)).grows();
    line(Kind::Toolbar, [spacer, part]).grows()
}

/// Vertically centres a single-line item (icon, single value, chevron) on the
/// height of line 1 (`TextStyle::Interface.line()`) without adding the row
/// text block's 4 px vertical inset.
fn first_line_box<'a, Message: 'a>(part: Part<'a, Message>) -> Part<'a, Message> {
    unconverted(layout::inset_child(
        part.into(),
        cosmic::iced::Padding::ZERO,
        Some(TextStyle::Interface.line()),
        None,
    ))
}

/// Aligns a single-line item (icon, single value, chevron) on the first line's
/// middle of a top-aligned row, through `row_text_block` so it shares the 4 px
/// top inset with the name beside it.
fn on_first_line<'a, Message: 'a>(part: Part<'a, Message>, top_aligned: bool) -> Part<'a, Message> {
    if top_aligned {
        row_text_block([first_line_box(part)])
    } else {
        part
    }
}

impl<'a, Message: Clone + 'static> IntoPart<'a, Message> for ListRow<'a, Message> {
    fn into_part(mut self) -> Part<'a, Message> {
        let a11y_label = self.a11y_label();
        let disabled = self.reason.disables();
        let selected = self.selected;
        let top_aligned = self.contents.name_lines > 1;
        let row_tip = Rc::new(RefCell::new(RowTip::default()));

        let more_name = format!("More about {}", self.name.text);
        let chevron_open = match &self.target {
            Target::Expands { open, .. } => Some(*open),
            _ => None,
        };
        let starts_msg = match &self.target {
            Target::Starts(message) => Some(message.clone()),
            _ => None,
        };

        let make_end = |narrow: bool| -> Vec<Part<'a, Message>> {
            let mut end = Vec::new();
            if let Some(toggle) = &self.contents.toggle {
                end.push(reveal_on_row(toggle.clone().into_part(), toggle.is_on()));
            }
            if !narrow && let Some(value) = &self.contents.value {
                let v = value.clone().into_part(false, disabled);
                if value.is_two_lines() {
                    end.push(row_text_block([v]));
                } else {
                    end.push(on_first_line(v, top_aligned));
                }
            }
            for action in &self.contents.actions {
                if !narrow || action.stays_when_narrow() {
                    end.push(action.clone().into_part());
                }
            }
            if self.contents.more {
                end.push(MenuButton::more(more_name.clone()).into());
            }
            if let Some(open) = chevron_open {
                let icon: Part<'a, Message> = UntoldIcon(Icon::silent(chevron(open))).into();
                end.push(on_first_line(icon, top_aligned));
            }
            end
        };

        let make_starts_target = |name_part: Part<'a, Message>,
                                  raw_icon: Option<Icon>|
         -> (Option<Part<'a, Message>>, Part<'a, Message>) {
            let Some(msg) = starts_msg.clone() else {
                let icon_part =
                    raw_icon.map(|icon| on_first_line(UntoldIcon(icon).into(), top_aligned));
                return (icon_part, name_part);
            };
            let inner = match raw_icon {
                Some(icon) => {
                    let icon_part: Part<'a, Message> = UntoldIcon(icon).into();
                    if top_aligned {
                        line_top_aligned(Kind::DenseRow, [first_line_box(icon_part), name_part])
                    } else {
                        line(Kind::DenseRow, [icon_part, name_part])
                    }
                }
                None => name_part,
            };
            let look = move |state: State, theme: &Theme| match state {
                State::Rest => Paint {
                    background: None,
                    overlay: None,
                    text: Ink::HolderWords,
                    icon: Ink::HolderIcons,
                    border: None,
                    corners: RowContour::Rounded.corners(theme),
                },
                _ => row_paint(selected, false, RowContour::Rounded, state, theme),
            };
            let mut press = Pressed::new(a11y_label.clone(), msg, look)
                .standing(Standing::Chosen(selected))
                .row_stop()
                .disabled(self.reason.clone());
            if let Some(selects) = self.selects.clone() {
                press = press.selects(move |s| selects(s));
            }
            // Suppress inner tip and duplicate disabled-reason mistake: the
            // outer row owns the unified tip and reports the row's mistake.
            let target = pressed(inner, Kind::RowList, press)
                .telling(|_| None)
                .mistaken(None);
            (None, target)
        };

        // Helper that builds one row arrangement.
        let build_arrangement = |narrow: bool, split_two_part: bool| -> Part<'a, Message> {
            let max_lines = if narrow { self.contents.name_lines } else { 1 };
            let name_part = self.name.part(
                selected,
                max_lines,
                narrow.then(|| Extent::characters(1)),
                &row_tip,
            );

            let (outer_icon, name_part) = make_starts_target(name_part, self.icon.clone());

            let detail_is_under = self.contents.detail_under || narrow || split_two_part;
            let text_block = if let Some(detail) = &self.contents.detail {
                if !detail_is_under {
                    let detail_p = detail_part(detail, true, disabled, false, &row_tip);
                    row_text_block([line(Kind::DenseRow, [name_part, detail_p])])
                } else {
                    let mut lines = vec![name_part];
                    let narrow_value = narrow
                        .then(|| self.contents.value.clone())
                        .flatten()
                        .map(|v| v.into_part(true, disabled));
                    match &detail.0 {
                        DetailKind::Plain {
                            first,
                            second: Some(second),
                        } if split_two_part || narrow => {
                            lines.push(caption(first.clone(), disabled, narrow, 1, &row_tip));
                            let second_p = caption(second.clone(), disabled, narrow, 1, &row_tip);
                            match narrow_value {
                                Some(val) => lines.push(line(Kind::DenseRow, [second_p, val])),
                                None => lines.push(second_p),
                            }
                        }
                        _ => {
                            // A single-part detail under the name shrinks and
                            // ellipsizes in Stage 1 too so running -> finished
                            // (or changing status text) never flips stages.
                            let shrinks = narrow || !detail.has_two_parts();
                            let d = detail_part(detail, true, disabled, shrinks, &row_tip);
                            match narrow_value {
                                Some(val) => lines.push(line(Kind::DenseRow, [d, val])),
                                None => lines.push(d),
                            }
                        }
                    }
                    row_text_block(lines)
                }
            } else if narrow && let Some(value) = &self.contents.value {
                let val = value.clone().into_part(true, disabled);
                row_text_block([name_part, right_aligned_line(val)])
            } else {
                row_text_block([name_part])
            };

            let mut row_parts = Vec::new();
            if let Some(icon) = outer_icon {
                row_parts.push(icon);
            }
            row_parts.push(text_block.grows());
            row_parts.extend(make_end(narrow));

            let assembled = if top_aligned {
                line_top_aligned(Kind::DenseRow, row_parts)
            } else {
                line(Kind::DenseRow, row_parts)
            };

            // In Stage 2, a dropped lower figure joins the row's unified tip.
            if narrow
                && let Some(lower) = self.contents.value.as_ref().and_then(RowValue::lower_words)
            {
                let lower = lower.to_owned();
                let tip_slot = Rc::clone(&row_tip);
                assembled.telling_in(move |_, _, _| {
                    tip_slot.borrow_mut().dropped_lower = Some(lower.clone());
                    None
                })
            } else {
                assembled
            }
        };

        let mut earlier = Vec::with_capacity(2);
        earlier.push(build_arrangement(false, false));
        if self
            .contents
            .detail
            .as_ref()
            .is_some_and(RowDetail::has_two_parts)
        {
            earlier.push(build_arrangement(false, true));
        }
        let last = build_arrangement(true, false);
        let content = own_root(earlier, last);

        let menu = complete_menu(
            self.menu.take(),
            self.contents.toggle.as_ref(),
            &self.contents.actions,
        );
        self.finish(content, a11y_label, row_tip, menu, RowInk::Standard)
    }
}

/// A conversation's buttons keep the holder's icon ink: a selected one
/// accents the title alone. An archived one fades its words, and keeps its
/// hover and press washes.
enum RowInk {
    Standard,
    Conversation,
    Archived,
}

impl<'a, Message: Clone + 'static, Contents> Row<'a, Message, Contents> {
    fn finish(
        self,
        content: Part<'a, Message>,
        a11y_label: String,
        row_tip: Rc<RefCell<RowTip>>,
        complete: Menu<Message>,
        ink: RowInk,
    ) -> Part<'a, Message> {
        let selected = self.selected;
        let icon_says = self.icon.as_ref().and_then(Icon::says);
        let reason_for_tip = self.reason.clone();
        let look = move |state: State, theme: &Theme| {
            let mut paint = row_paint(selected, false, RowContour::Rounded, state, theme);
            if state == State::Disabled {
                return paint;
            }
            match ink {
                RowInk::Standard => {}
                RowInk::Conversation => paint.icon = Ink::HolderIcons,
                RowInk::Archived => {
                    let faded =
                        row_paint(selected, false, RowContour::Rounded, State::Disabled, theme);
                    paint.text = faded.text;
                    paint.icon = Ink::HolderIcons;
                }
            }
            paint
        };
        let mut press = match self.target {
            Target::Opens(message) => Pressed::new(a11y_label, message, look)
                .standing(Standing::Chosen(selected))
                .row_stop(),
            Target::Expands { open, message } => Pressed::new(a11y_label, message, look)
                .standing(Standing::Opens(open))
                .row_stop(),
            Target::Shows => Pressed::passive(a11y_label, look)
                .standing(Standing::Chosen(selected))
                .row_stop(),
            Target::Starts(_) => {
                Pressed::passive(a11y_label, look).standing(Standing::Chosen(selected))
            }
        }
        .reveals()
        .disabled(self.reason);
        if let Some(selects) = self.selects {
            press = press.selects(move |s| selects(s));
        }

        let part = pressed(content, Kind::DenseRow, press)
            .grows()
            .telling_in(move |_, _, said| {
                let recorded = std::mem::take(&mut *row_tip.borrow_mut());
                let mut lines: Vec<&str> = Vec::new();
                if let Some(name) = recorded.cut_name.as_deref() {
                    lines.push(name);
                }
                for detail in &recorded.cut_detail {
                    lines.push(detail.as_str());
                }
                if let Some(lower) = recorded.dropped_lower.as_deref() {
                    lines.push(lower);
                }
                if let Some(icon) = icon_says.as_deref() {
                    lines.push(icon);
                }
                if let Some(said) = said.as_ref().and_then(TipText::words) {
                    lines.push(said);
                }
                if let Some(why) = reason_for_tip.words() {
                    lines.push(why);
                }
                Some(TipText::lines(lines.into_iter().map(Some)))
            });
        if complete.is_empty() {
            part
        } else {
            part.menu(complete)
        }
    }
}

impl<'a, Message: 'a, Contents> From<Row<'a, Message, Contents>> for Part<'a, Message>
where
    Row<'a, Message, Contents>: IntoPart<'a, Message>,
{
    fn from(row: Row<'a, Message, Contents>) -> Self {
        row.into_part()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;
    use crate::view::part_tests::named;
    use crate::view::{InterfaceSize, Mistake, View, column, stages};
    use crate::window::fixture::Mounted;
    use cosmic::Element;
    use cosmic::iced::keyboard::{self, Modifiers, key::Named};
    use cosmic::iced::{Event, Point, Size, mouse};
    use cosmic::widget::icon;
    use std::time::Instant;

    #[derive(Clone, Debug, PartialEq)]
    enum Msg {
        Open,
        Start,
        Expand,
        Select(RowSelect),
        Star,
        Paste,
        Copy,
        Terminal,
        #[cfg(feature = "a11y")]
        Remove,
        Edit,
    }

    // A drawing of its own: a machine without an icon theme draws nothing for
    // a name, and a test that looks for the toggle would then find none.
    const STAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M8 1l2 5h5l-4 3 2 6-5-4-5 4 2-6-4-3h5z"/></svg>"#;

    fn star(on: bool) -> RowToggle<Msg> {
        RowToggle::new(
            icon::from_svg_bytes(STAR).symbolic(true),
            "Favourite",
            on,
            ["Add to favourites", "Remove from favourites"],
            Msg::Star,
        )
    }

    fn row_box<M: Clone + 'static>(part: Part<'_, M>, width: f32) -> cosmic::iced::Rectangle {
        let view: View<'_, M> = stages(Vec::<Part<'_, M>>::new(), part.named("row"));
        let room = Size::new(width, 400.0);
        assert_eq!(view.problems(&renderer(), room), [], "width={width}");
        named(&view.shown(&renderer(), room).boxes(), "row")
    }

    // Every combination of value, toggle and buttons lays out cleanly in wide
    // and narrow stages with one height across states (rest, selected,
    // disabled): 32 px for one line with any toggle or button, 46 px for name
    // + detail, 66 px for 2-line name + detail.
    #[test]
    fn combinations_lay_out_and_keep_one_height_across_states() {
        for has_value in [false, true] {
            for toggle_state in [None, Some(false), Some(true)] {
                for has_buttons in [false, true] {
                    let build = |selected: bool, disabled: bool| {
                        let mut r = ListRow::opens("Item name", Msg::Open)
                            .icon(Icon::silent(icon::from_name("folder-symbolic")))
                            .selected(selected);
                        if has_value {
                            r = r.value("3:42");
                        }
                        if let Some(on) = toggle_state {
                            r = r.toggle(star(on));
                        }
                        if has_buttons {
                            r = r
                                .button(RowAction::worded("Paste", Msg::Paste))
                                .button(
                                    RowAction::new(
                                        icon::from_name("edit-copy-symbolic"),
                                        "Copy",
                                        Msg::Copy,
                                    )
                                    .or_in_menu(),
                                )
                                .more();
                        }
                        if disabled {
                            r = r.disabled("Read-only");
                        }
                        r.into_part()
                    };
                    for width in [380.0, 200.0] {
                        let rest = row_box(build(false, false), width);
                        let sel = row_box(build(true, false), width);
                        let dis = row_box(build(false, true), width);
                        assert_eq!(
                            rest.height, sel.height,
                            "val={has_value} tog={toggle_state:?} btn={has_buttons} w={width}"
                        );
                        assert_eq!(
                            rest.height, dis.height,
                            "val={has_value} tog={toggle_state:?} btn={has_buttons} w={width}"
                        );
                        if width == 380.0 {
                            assert_eq!(
                                rest.height, 32.0,
                                "one-line wide row must be 32 px: val={has_value} tog={toggle_state:?} btn={has_buttons}"
                            );
                        }
                    }
                }
            }
        }
    }

    // The agent row arrangement: wide is 46 px with two figures; narrow wraps
    // the 2-line title to 66 px with ellipsized outcome and upper figure on
    // the last line; running, success and failure all share one height (P9).
    #[test]
    fn agent_row_arrangement_wide_and_narrow_keeps_one_height() {
        let make = |detail: RowDetail<'static>, running: bool, selected: bool| {
            ListRow::opens("Audit the sidebar and menus", Msg::Open)
                .icon(Icon::silent(icon::from_name("system-run-symbolic")))
                .name_lines(2)
                .detail_under()
                .detail(detail)
                .value(Figures::new("1 min 35").under("48.2k").running(running))
                .selected(selected)
                .into_part()
        };
        let variants = [
            (RowDetail::new("Reading src/sidebar.rs"), true),
            (Outcome::success("Reading src/sidebar.rs").into(), false),
            (Outcome::failure("Reading src/sidebar.rs").into(), false),
        ];
        for (detail, running) in variants {
            let wide = row_box(make(detail.clone(), running, false), 340.0);
            let wide_sel = row_box(make(detail.clone(), running, true), 340.0);
            assert_eq!(wide.height, 46.0);
            assert_eq!(wide_sel.height, 46.0);

            let narrow = row_box(make(detail.clone(), running, false), 220.0);
            let narrow_sel = row_box(make(detail, running, true), 220.0);
            assert_eq!(narrow.height, 66.0);
            assert_eq!(narrow_sel.height, 66.0);
        }
    }

    // Small disclosure line arrangement (disclosure-line.png): expands with
    // Tally("1 failed  8"), 32 px high, open and closed.
    #[test]
    fn small_disclosure_line_arrangement() {
        for open in [false, true] {
            let r = ListRow::expands("Finished", open, Msg::Expand)
                .icon(Icon::silent(icon::from_name("emblem-ok-symbolic")))
                .value(Tally::new(8).failed(1));
            let b = row_box(r.into_part(), 340.0);
            assert_eq!(b.height, 32.0);
        }
    }

    // Machine row two-part detail: inline at 340 px (46 px high), second part
    // underneath at 230 px (64 px high).
    #[test]
    fn two_part_detail_wraps_second_part_under_first() {
        let make = || {
            ListRow::opens("elm", Msg::Open)
                .icon(Icon::silent(icon::from_name("computer-symbolic")))
                .detail(RowDetail::of_two("CPU 97 % · Memory 53 %", "2 CI jobs"))
                .detail_under()
                .button(RowAction::new(
                    icon::from_name("utilities-terminal-symbolic"),
                    "Open a terminal",
                    Msg::Terminal,
                ))
                .into_part()
        };
        assert_eq!(row_box(make(), 340.0).height, 46.0);
        assert_eq!(row_box(make(), 230.0).height, 64.0);
    }

    // Password row with worded Tertiary Paste, Copy (.or_in_menu()) and ⋮:
    // 32 px high in both stages; Copy leaves the row in narrow width while
    // Paste and ⋮ remain.
    #[test]
    fn password_row_keeps_paste_and_drops_copy_in_narrow_stage() {
        let make = || {
            ListRow::opens("Backup key", Msg::Open)
                .icon(Icon::silent(icon::from_name("dialog-password-symbolic")))
                .button(RowAction::worded("Paste", Msg::Paste))
                .button(
                    RowAction::new(icon::from_name("edit-copy-symbolic"), "Copy", Msg::Copy)
                        .or_in_menu(),
                )
                .more()
                .into_part()
        };
        assert_eq!(row_box(make(), 300.0).height, 32.0);
        assert_eq!(row_box(make(), 210.0).height, 32.0);
    }

    // All four constructors (opens, starts, expands, shows) have the right
    // plain-click target, and all four take Ctrl+click (Toggle) and
    // Shift+click (Range) across the whole row.
    #[test]
    fn four_targets_and_ctrl_shift_selection() {
        let make = |kind: usize| -> Part<'static, Msg> {
            let icon = Icon::silent(icon::from_name("folder-symbolic"));
            match kind {
                0 => ListRow::opens("Harbour", Msg::Open),
                1 => ListRow::starts("Harbour", Msg::Start),
                2 => ListRow::expands("Harbour", false, Msg::Expand),
                _ => ListRow::shows("Harbour"),
            }
            .icon(icon)
            .value("3:42")
            .selects(Msg::Select)
            .named("row")
        };

        let room = Size::new(340.0, 120.0);
        for (kind, on_name, on_tail) in [
            (0, vec![Msg::Open], vec![Msg::Open]),
            (1, vec![Msg::Start], vec![]),
            (2, vec![Msg::Expand], vec![Msg::Expand]),
            (3, vec![], vec![]),
        ] {
            let boxes = stages(Vec::<Part<'static, Msg>>::new(), make(kind))
                .shown(&renderer(), room)
                .boxes();
            let row_rect = named(&boxes, "row");
            let name_pt = Point::new(row_rect.x + 40.0, row_rect.center_y());
            let tail_pt = Point::new(row_rect.x + row_rect.width - 20.0, row_rect.center_y());

            let view = move || -> Element<'static, Msg> {
                stages(Vec::<Part<'static, Msg>>::new(), make(kind)).into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());

            assert_eq!(
                window.press(&view, name_pt, mouse::Button::Left),
                on_name,
                "plain name kind={kind}"
            );
            assert_eq!(
                window.press(&view, tail_pt, mouse::Button::Left),
                on_tail,
                "plain tail kind={kind}"
            );

            // Ctrl+click selects on both name and tail in all four kinds.
            window.send(
                &view,
                &[Event::Keyboard(keyboard::Event::ModifiersChanged(
                    Modifiers::CTRL,
                ))],
            );
            assert_eq!(
                window.press(&view, name_pt, mouse::Button::Left),
                [Msg::Select(RowSelect::Toggle)],
                "ctrl name kind={kind}"
            );
            assert_eq!(
                window.press(&view, tail_pt, mouse::Button::Left),
                [Msg::Select(RowSelect::Toggle)],
                "ctrl tail kind={kind}"
            );

            // Shift+click selects Range on both name and tail in all four kinds.
            window.send(
                &view,
                &[Event::Keyboard(keyboard::Event::ModifiersChanged(
                    Modifiers::SHIFT,
                ))],
            );
            assert_eq!(
                window.press(&view, tail_pt, mouse::Button::Left),
                [Msg::Select(RowSelect::Range)],
                "shift tail kind={kind}"
            );
        }
    }

    // A long title still wraps in the wide stage. The time stands where
    // both controls will be, or beside the location when they leave the row.
    #[test]
    fn rows_and_headings_time_shares_the_controls_place() {
        let row = |selected, when| {
            ConversationRow::new(
                "Making a shelter for the seedlings in the garden",
                when,
                Msg::Open,
            )
            .icon(Icon::silent(icon::from_name("pin-symbolic")))
            .place("Garden")
            .message("The seedlings are ready.")
            .pin(false, Msg::Star)
            .archive(Msg::Edit)
            .selected(selected)
            .named("row")
        };
        for width in [276.0, 232.0] {
            let room = Size::new(width, 180.0);
            let plan = |selected| {
                let view = stages(Vec::<Part<'_, Msg>>::new(), row(selected, "2 h"));
                assert_eq!(view.problems(&renderer(), room), []);
                view.shown(&renderer(), room).boxes()
            };
            let boxes = plan(false);
            assert_eq!(boxes, plan(true));
            let title = named(&boxes, "row/title");
            assert_eq!(title.height, 2.0 * TextStyle::Interface.line());
            let view = |selected, when| {
                move || -> Element<'static, Msg> {
                    stages(Vec::<Part<'_, Msg>>::new(), row(selected, when)).into()
                }
            };
            let mut window = Mounted::new(room);
            let mut other = Mounted::new(room);
            let a = view(false, "2 h");
            let b = view(false, "7 h");
            let wide = width == 276.0;
            let slot = named(&boxes, if wide { "row/end" } else { "row/time" });
            let pixels = |image: Vec<u8>| pixels_in(&image, room, slot);
            assert_ne!(pixels(window.drawn(&a)), pixels(other.drawn(&b)));
            window.point(&a, title.center());
            other.point(&b, title.center());
            assert_eq!(pixels(window.drawn(&a)) == pixels(other.drawn(&b)), wide);
            // A selected row shows the controls with no pointer near.
            let chosen = |when| pixels(Mounted::new(room).drawn(&view(true, when)));
            assert_eq!(chosen("2 h") == chosen("7 h"), wide);
            if wide {
                assert!(slot.x >= title.x + title.width);
                window.tab(&a, false);
                for _ in 0..2 {
                    let button = window.tab(&a, false).expect("a row action");
                    assert!(slot.contains(button.center()), "{slot:?} {button:?}");
                }
            } else {
                assert!(slot.y >= title.y + title.height);
                assert!(!boxes.iter().any(|(name, _)| name == "row/end"));
            }
        }
    }

    // A button alone is narrower than "40 min", and stands where that ends.
    #[test]
    fn rows_and_headings_one_button_ends_where_a_longer_time_does() {
        let row = || {
            ConversationRow::new("Garden plans", "40 min", Msg::Open)
                .archive(Msg::Edit)
                .named("row")
        };
        let room = Size::new(340.0, 120.0);
        let view = stages(Vec::<Part<'_, Msg>>::new(), row());
        let place = named(&view.shown(&renderer(), room).boxes(), "row/end");
        let view =
            || -> Element<'static, Msg> { stages(Vec::<Part<'_, Msg>>::new(), row()).into() };
        let mut window = Mounted::new(room);
        window.tab(&view, false);
        let button = window.tab(&view, false).expect("the Archive button");
        assert!(button.width < place.width);
        assert_eq!(button.x + button.width, place.x + place.width);
    }

    // In a narrow row the menu is the only way to Pin and Archive.
    #[test]
    fn rows_and_headings_menu_has_pin_and_archive() {
        let view = || -> Element<'static, Msg> {
            let row = ConversationRow::new("Garden plans", "2 h", Msg::Open)
                .pin(false, Msg::Star)
                .archive(Msg::Edit)
                .named("row");
            stages(Vec::<Part<'_, Msg>>::new(), row).into()
        };
        for (words, sends) in [("Pin", Msg::Star), ("Archive", Msg::Edit)] {
            let mut window = Mounted::new(Size::new(232.0, 300.0));
            window.frame(&view, Instant::now());
            window.press(&view, Point::new(40.0, 12.0), mouse::Button::Right);
            let item = window.menu_row(words).expect(words);
            assert_eq!(
                window.press(&view, item.center(), mouse::Button::Left),
                [sends]
            );
        }
    }

    // A pin takes the place of the icon and not of its mark.
    #[cfg(feature = "a11y")]
    #[test]
    fn rows_and_headings_pinned_conversation_says_so() {
        use crate::view::{Mark, part_tests::told};
        for (pinned, name) in [
            (false, "Garden plans, Agent, needs an answer, 2 h"),
            (true, "Garden plans, Pinned, needs an answer, 2 h"),
        ] {
            let row = ConversationRow::new("Garden plans", "2 h", Msg::Open)
                .icon(
                    Icon::new(icon::from_name("system-run-symbolic"), "Agent")
                        .mark(Some(Mark::waiting("needs an answer"))),
                )
                .pin(pinned, Msg::Star);
            let heard = told(&row.into(), Size::new(340.0, 120.0));
            assert!(heard.iter().any(|node| node.label() == Some(name)));
        }
    }

    fn pixels_in(rgba: &[u8], room: Size, rect: cosmic::iced::Rectangle) -> Vec<u8> {
        let w = room.width.round() as usize;
        let h = room.height.round() as usize;
        let x0 = (rect.x.floor().max(0.0) as usize).min(w);
        let x1 = ((rect.x + rect.width).ceil().max(0.0) as usize).min(w);
        let y0 = (rect.y.floor().max(0.0) as usize).min(h);
        let y1 = ((rect.y + rect.height).ceil().max(0.0) as usize).min(h);
        let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
        for y in y0..y1 {
            let start = (y * w + x0) * 4;
            let end = (y * w + x1) * 4;
            if let Some(slice) = rgba.get(start..end) {
                out.extend_from_slice(slice);
            }
        }
        out
    }

    // An off toggle stays hidden in its own box at rest (matching a row with
    // no toggle), appears inside its box when focus enters the row, and can be
    // reached with Tab and activated with Enter.
    #[test]
    fn off_toggle_is_reached_and_activated_with_keys() {
        let room = Size::new(340.0, 120.0);
        let make = |with_toggle: bool| -> Part<'static, Msg> {
            let mut row = ListRow::opens("elm", Msg::Open);
            if with_toggle {
                row = row.toggle(star(false));
            }
            row.value("3:42").named("row")
        };
        let view_with = move || -> Element<'static, Msg> {
            stages(Vec::<Part<'static, Msg>>::new(), make(true)).into()
        };
        let view_without = move || -> Element<'static, Msg> {
            stages(Vec::<Part<'static, Msg>>::new(), make(false)).into()
        };

        let mut with_win = Mounted::new(room);
        let mut without_win = Mounted::new(room);
        with_win.frame(&view_with, Instant::now());
        without_win.frame(&view_without, Instant::now());

        // Locate the toggle's exact bounds by focusing it with Tab twice.
        with_win.tab(&view_with, false);
        with_win.tab(&view_with, false);
        let mut probe = crate::focus::FocusProbe::default();
        with_win.operate(&view_with, &mut probe);
        let toggle_box = probe.focused_bounds().expect("focused toggle bounds");
        assert_eq!(with_win.key(&view_with, Named::Enter), [Msg::Star]);

        // Compare the toggle's own pixel box in a fresh pair of mounted
        // windows so row focus outline / hover wash alone cannot pass the test.
        let mut with_win = Mounted::new(room);
        let mut without_win = Mounted::new(room);
        with_win.frame(&view_with, Instant::now());
        without_win.frame(&view_without, Instant::now());
        let away = Point::new(room.width - 1.0, room.height - 1.0);
        with_win.point(&view_with, away);
        without_win.point(&view_without, away);
        assert_eq!(
            pixels_in(&with_win.drawn(&view_with), room, toggle_box),
            pixels_in(&without_win.drawn(&view_without), room, toggle_box),
            "off toggle must draw nothing in its box at rest"
        );

        // First Tab focuses the row: the toggle is now drawn in its box.
        with_win.tab(&view_with, false);
        without_win.tab(&view_without, false);
        assert_ne!(
            pixels_in(&with_win.drawn(&view_with), room, toggle_box),
            pixels_in(&without_win.drawn(&view_without), room, toggle_box),
            "focus in row must draw the off toggle in its box"
        );
    }

    // Assistive technology receives name, detail/outcome, value/tally, icon
    // mark in words (once, with no duplicate Role::Image), selected or
    // expanded state, and ListItem with selected state on `shows` rows.
    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_hears_words_standing_and_controls() {
        use crate::view::MenuItem;
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::{Role, Toggled};

        let make_a11y = |part: Part<'static, Msg>| {
            let _window = crate::window::Context::default().enter();
            let mut element: Element<'static, Msg> =
                stages(Vec::<Part<'static, Msg>>::new(), part).into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(340.0, 200.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            element
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable)
        };

        let open_row = ListRow::opens("Audit", Msg::Open)
            .icon(
                Icon::new(icon::from_name("system-run-symbolic"), "Agent")
                    .mark(Some(crate::view::Mark::waiting("needs an answer"))),
            )
            .detail(Outcome::failure("Reading notes.txt"))
            .value(Figures::new("1 min 35").under("48.2k"))
            .toggle(star(true))
            .button(RowAction::destructive(
                icon::from_name("edit-delete-symbolic"),
                "Remove",
                Msg::Remove,
            ))
            .menu(Menu::new().item(MenuItem::new("Edit", Msg::Edit)))
            .selected(true)
            .named("agent");
        let told = make_a11y(open_row);
        let all_nodes: Vec<_> = told
            .root()
            .iter()
            .chain(told.children())
            .map(|n| n.node())
            .collect();
        let buttons: Vec<_> = all_nodes
            .iter()
            .copied()
            .filter(|n| n.role() == Role::Button)
            .collect();
        let row_node = buttons
            .iter()
            .find(|n| n.label().is_some_and(|l| l.contains("Audit")))
            .expect("row button");
        assert_eq!(
            row_node.label(),
            Some("Audit, Agent, needs an answer, Failed: Reading notes.txt, 1 min 35, 48.2k")
        );
        assert_eq!(row_node.toggled(), Some(Toggled::True));
        assert!(
            buttons
                .iter()
                .any(|n| n.label() == Some("Favourite") && n.toggled() == Some(Toggled::True))
        );
        assert!(buttons.iter().any(|n| n.label() == Some("Remove")));
        // Finding 7: icon words are spoken once in the row label, never again
        // as an inner Role::Image node.
        let images_with_words: Vec<_> = all_nodes
            .iter()
            .copied()
            .filter(|n| n.role() == Role::Image && n.label().is_some())
            .collect();
        assert!(
            images_with_words.is_empty(),
            "leading row icon must be untold; found {images_with_words:?}"
        );

        let disc = ListRow::expands("Finished", true, Msg::Expand)
            .value(Tally::new(8).failed(1))
            .named("finished");
        let told = make_a11y(disc);
        let disc_node = told
            .root()
            .iter()
            .chain(told.children())
            .map(|n| n.node())
            .find(|n| n.label() == Some("Finished, 8, 1 failed"))
            .expect("disclosure button");
        assert_eq!(disc_node.is_expanded(), Some(true));

        // Finding 6: a read-only `shows` row is a Role::ListItem with its
        // words and its selected state.
        for selected in [false, true] {
            let shown_row = ListRow::shows("Harbour")
                .value("3:42")
                .selected(selected)
                .named("shown");
            let told = make_a11y(shown_row);
            let item_node = told
                .root()
                .iter()
                .chain(told.children())
                .map(|n| n.node())
                .find(|n| n.role() == Role::ListItem)
                .expect("shows row must expose Role::ListItem");
            assert_eq!(item_node.label(), Some("Harbour, 3:42"));
            assert_eq!(item_node.is_selected(), Some(selected));
        }
    }

    // Finding 8: nothing written vanishes silently — a second menu reports
    // MenuAlready, `.more()` with no items reports OpensNothing, and a blank
    // Outcome reports StatusWithNoWords.
    #[test]
    fn mistakes_catch_second_menu_empty_more_and_blank_outcome() {
        use crate::view::MenuItem;
        let room = Size::new(340.0, 200.0);

        let second_menu = ListRow::opens("elm", Msg::Open)
            .toggle(star(false))
            .named("elm")
            .menu(Menu::new().item(MenuItem::new("Edit", Msg::Edit)));
        let mistakes: Vec<_> = stages(Vec::<Part<'_, Msg>>::new(), second_menu)
            .problems(&renderer(), room)
            .into_iter()
            .map(|p| p.mistake)
            .collect();
        assert_eq!(mistakes, [Mistake::MenuAlready]);

        let empty_more = ListRow::opens("elm", Msg::Open).more().named("elm");
        let mistakes: Vec<_> = stages(Vec::<Part<'_, Msg>>::new(), empty_more)
            .problems(&renderer(), room)
            .into_iter()
            .map(|p| p.mistake)
            .collect();
        assert_eq!(mistakes, [Mistake::OpensNothing]);

        for blank in ["", "   "] {
            let blank_outcome = ListRow::opens("Audit", Msg::Open)
                .detail(Outcome::failure(blank))
                .named("audit");
            let mistakes: Vec<_> = stages(Vec::<Part<'_, Msg>>::new(), blank_outcome)
                .problems(&renderer(), room)
                .into_iter()
                .map(|p| p.mistake)
                .collect();
            assert_eq!(mistakes, [Mistake::StatusWithNoWords], "blank={blank:?}");
        }
    }

    // Finding 9: `starts` with an icon has the 4 px inset once (32 px for one
    // line at both name_lines(1) and name_lines(2)), and in a top-aligned
    // multi-line row a single value and chevron stand on the first line's
    // middle (below the 4 px top inset, not flush with y = 0).
    #[test]
    fn starts_inset_once_and_top_aligned_end_stands_on_first_line() {
        for lines in [1_u16, 2] {
            let starts = ListRow::starts("Track", Msg::Start)
                .icon(Icon::silent(icon::from_name("audio-x-generic-symbolic")))
                .name_lines(lines)
                .value("3:42")
                .into_part();
            assert_eq!(
                row_box(starts, 340.0).height,
                32.0,
                "one-line starts with icon must be 32 px (name_lines={lines})"
            );
        }

        // Top-aligned 2-line row with a single value: check that the drawn
        // ink of the single value sits in y = 4..24 (first line, with 4 px top
        // inset) and has zero ink in y = 0..4.
        let room = Size::new(260.0, 100.0);
        let with_val = || -> Element<'static, Msg> {
            let row = ListRow::opens("Audit the sidebar and menus", Msg::Open)
                .icon(Icon::silent(icon::from_name("system-run-symbolic")))
                .name_lines(2)
                .detail_under()
                .detail("Reading src/sidebar.rs")
                .value("1 min 35")
                .named("row");
            stages(Vec::<Part<'static, Msg>>::new(), row).into()
        };
        let without_val = || -> Element<'static, Msg> {
            let row = ListRow::opens("Audit the sidebar and menus", Msg::Open)
                .icon(Icon::silent(icon::from_name("system-run-symbolic")))
                .name_lines(2)
                .detail_under()
                .detail("Reading src/sidebar.rs")
                .named("row");
            stages(Vec::<Part<'static, Msg>>::new(), row).into()
        };
        // Wide room (340 px) puts the single value at the top-right end of the
        // 46 px top-aligned row.
        let wide_room = Size::new(340.0, 100.0);
        let mut win_a = Mounted::new(wide_room);
        let mut win_b = Mounted::new(wide_room);
        win_a.frame(&with_val, Instant::now());
        win_b.frame(&without_val, Instant::now());
        let px_a = win_a.drawn(&with_val);
        let px_b = win_b.drawn(&without_val);
        let w = wide_room.width as usize;
        // Find the vertical span of differing pixels in the rightmost 80 px.
        let mut min_y = usize::MAX;
        let mut max_y = 0usize;
        for y in 0..46usize {
            for x in (w - 80)..w {
                let i = (y * w + x) * 4;
                if px_a.get(i..i + 4) != px_b.get(i..i + 4) {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        assert!(min_y <= max_y, "single value must draw visible pixels");
        assert!(
            min_y >= 6,
            "single value must stand below the 4 px top inset on line 1, got min_y={min_y}..={max_y}"
        );
        let mid_y = (min_y + max_y) as f32 / 2.0;
        assert!(
            (mid_y - 14.0).abs() <= 3.0,
            "single value middle must align with line 1 (14 px), got {mid_y} ({min_y}..={max_y})"
        );

        // Top-aligned 2-line `expands` row: its chevron also stands on line 1
        // (middle near 14 px, below the 4 px top inset).
        let with_chevron = || -> Element<'static, Msg> {
            let row = ListRow::expands("Audit the sidebar and menus", false, Msg::Expand)
                .icon(Icon::silent(icon::from_name("system-run-symbolic")))
                .name_lines(2)
                .detail_under()
                .detail("Reading src/sidebar.rs")
                .named("row");
            stages(Vec::<Part<'static, Msg>>::new(), row).into()
        };
        let mut win_c = Mounted::new(wide_room);
        win_c.frame(&with_chevron, Instant::now());
        let px_c = win_c.drawn(&with_chevron);
        let mut c_min_y = usize::MAX;
        let mut c_max_y = 0usize;
        for y in 0..46usize {
            for x in (w - 40)..w {
                let i = (y * w + x) * 4;
                if px_c.get(i..i + 4) != px_b.get(i..i + 4) {
                    c_min_y = c_min_y.min(y);
                    c_max_y = c_max_y.max(y);
                }
            }
        }
        assert!(c_min_y <= c_max_y, "chevron must draw visible pixels");
        assert!(
            c_min_y >= 6,
            "chevron must stand below the 4 px top inset on line 1, got {c_min_y}..={c_max_y}"
        );
        let c_mid_y = (c_min_y + c_max_y) as f32 / 2.0;
        assert!(
            (c_mid_y - 14.0).abs() <= 3.0,
            "chevron middle must align with line 1 (14 px), got {c_mid_y} ({c_min_y}..={c_max_y})"
        );
        let _ = room;
    }

    // Finding 10: a row has one unified tooltip — hovering over a cut name in
    // Stage 2 anchors to the whole row (no inner tip shadows it) and shows the
    // cut name, the dropped lower figure, and the disabled reason together.
    #[test]
    fn unified_row_tip_combines_cut_name_lower_figure_and_reason() {
        let room = Size::new(240.0, 260.0);
        let make = |long_name: bool, with_lower: bool, reason: Option<&'static str>| {
            let mut figs = Figures::new("1 min 35");
            if with_lower {
                figs = figs.under("48.2k");
            }
            let name = if long_name {
                "Audit the sidebar and menus carefully across every panel and window"
            } else {
                "Audit the sidebar and menus"
            };
            let mut row = ListRow::opens(name, Msg::Open)
                .name_lines(2)
                .detail_under()
                .detail("Reading src/sidebar.rs")
                .value(figs);
            if let Some(why) = reason {
                row = row.disabled(why);
            }
            row.named("row")
        };
        let rect = {
            let view = stages(
                Vec::<Part<'static, Msg>>::new(),
                make(true, true, Some("Read-only")),
            );
            named(&view.shown(&renderer(), room).boxes(), "row")
        };
        // Hover over the cut name at the left of the row.
        let over_name = Point::new(rect.x + 24.0, rect.y + 14.0);
        let over_right = Point::new(rect.x + rect.width - 16.0, rect.y + 14.0);

        let draw_tip = |long_name: bool, with_lower: bool, reason: Option<&'static str>| {
            let view = move || -> Element<'static, Msg> {
                stages(
                    Vec::<Part<'static, Msg>>::new(),
                    make(long_name, with_lower, reason),
                )
                .into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            window.point(&view, over_name);
            let source_on_name = window.hovered();
            window.wait(&view);
            let anchor = window.informing();
            let pixels = window.drawn(&view);
            window.point(&view, over_right);
            let source_on_right = window.hovered();
            (source_on_name, source_on_right, anchor, pixels)
        };

        let (src_name, src_right, anchor, full_px) = draw_tip(true, true, Some("Read-only"));
        assert!(src_name.is_some());
        assert_eq!(
            src_name, src_right,
            "cut name must not have its own inner tip shadowing the row's tip"
        );
        let anchor = anchor.expect("unified row tip must be visible");
        assert!(
            anchor.x >= rect.x
                && anchor.y >= rect.y
                && anchor.x + anchor.width <= rect.x + rect.width
                && anchor.y + anchor.height <= rect.y + rect.height,
            "tip anchor must lie within the row: {anchor:?} in {rect:?}"
        );

        // Compare only the hover-card area below the row so differences in the
        // row's own text or disabled ink cannot fool the test.
        let below_row = cosmic::iced::Rectangle {
            x: 0.0,
            y: rect.y + rect.height,
            width: room.width,
            height: room.height - (rect.y + rect.height),
        };
        let full_card = pixels_in(&full_px, room, below_row);

        let (_, _, _, no_reason_px) = draw_tip(true, true, None);
        assert!(
            full_card != pixels_in(&no_reason_px, room, below_row),
            "disabled reason must appear in the hover card even when name is cut and lower figure dropped"
        );

        let (_, _, _, no_lower_px) = draw_tip(true, false, Some("Read-only"));
        assert!(
            full_card != pixels_in(&no_lower_px, room, below_row),
            "dropped lower figure must appear in the unified row hover card"
        );

        let (_, _, _, uncut_name_px) = draw_tip(false, true, Some("Read-only"));
        assert!(
            full_card != pixels_in(&uncut_name_px, room, below_row),
            "cut name must appear in the unified row hover card"
        );
    }

    // Promoted: from running to finished, a single-part detail under the name
    // never changes the row's stage — across every width 200..=400, with short
    // and long plain or outcome details, name, value and height all stay.
    #[test]
    fn detail_under_never_changes_stage_between_running_and_finished() {
        use cosmic::iced::advanced::layout as iced_layout;
        use cosmic::iced::advanced::widget::Tree;

        fn collect_leaves(
            node: &iced_layout::Node,
            offset: cosmic::iced::Vector,
            out: &mut Vec<cosmic::iced::Rectangle>,
        ) {
            let bounds = node.bounds() + offset;
            if node.children().is_empty() {
                if bounds.width > 0.0 && bounds.height > 0.0 {
                    out.push(bounds);
                }
            } else {
                let next = cosmic::iced::Vector::new(bounds.x, bounds.y);
                for child in node.children() {
                    collect_leaves(child, next, out);
                }
            }
        }

        let measure =
            |name: &'static str, detail: RowDetail<'static>, running: bool, width: f32| {
                let row = ListRow::opens(name, Msg::Open)
                    .icon(Icon::silent(icon::from_name("system-run-symbolic")))
                    .name_lines(2)
                    .detail_under()
                    .detail(detail)
                    .value(Figures::new("1 min 35").under("48.2k").running(running))
                    .named("row");
                let room = Size::new(width, 400.0);
                let view = stages(Vec::<Part<'static, Msg>>::new(), row);
                assert_eq!(view.problems(&renderer(), room), [], "w={width}");
                let mut element: Element<'static, Msg> = view.into();
                let mut tree = Tree::new(&element);
                tree.diff(&mut element);
                let limits = iced_layout::Limits::new(Size::ZERO, room);
                let node = element
                    .as_widget_mut()
                    .layout(&mut tree, &renderer(), &limits);
                let mut leaves = Vec::new();
                collect_leaves(&node, cosmic::iced::Vector::ZERO, &mut leaves);
                let height = node.size().height;
                // Leaf 0 is the icon; leaf 1 is the name; the rightmost leaf is
                // the Figures value (two-line at top-right in Stage 1, or
                // single-line at bottom-right in Stage 2).
                let name_box = leaves.get(1).copied().expect("name leaf");
                let value_box = leaves
                    .iter()
                    .copied()
                    .max_by(|a, b| (a.x + a.width).total_cmp(&(b.x + b.width)))
                    .expect("value leaf");
                (height, name_box, value_box)
            };

        let variants = [
            (RowDetail::new("Idle"), true),
            (
                RowDetail::new("Reading crates/household-widgets/src/view_list_row.rs"),
                true,
            ),
            (Outcome::success("Done").into(), false),
            (
                Outcome::failure(
                    "Connection timed out while reading crates/household-widgets/src/view_list_row.rs",
                )
                .into(),
                false,
            ),
        ];
        // Check both a wrapping two-line name and a short one-line name (where
        // height alone would be 46 in both stages if Stage 1 flipped to Stage 2).
        for name in ["Audit the sidebar and menus", "Audit"] {
            for width in 200..=400 {
                let w = width as f32;
                let baseline = measure(name, variants[0].0.clone(), variants[0].1, w);
                for (idx, (detail, running)) in variants.iter().enumerate().skip(1) {
                    let got = measure(name, detail.clone(), *running, w);
                    assert_eq!(
                        got, baseline,
                        "name={name:?} width={width} variant={idx}: name, value and height must stay"
                    );
                }
            }
        }
    }

    // Heights scale across all three interface sizes.
    #[test]
    fn heights_scale_with_interface_size() {
        for size in InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let one = row_box(ListRow::opens("Item", Msg::Open).into_part(), 340.0);
            assert_eq!(one.height, crate::spacing::control_height(), "{size:?}");
            let two = row_box(
                ListRow::opens("Item", Msg::Open)
                    .detail("Detail")
                    .detail_under()
                    .into_part(),
                340.0,
            );
            let expected_two = TextStyle::Interface.line()
                + TextStyle::Caption.line()
                + 2.0 * crate::spacing::SPACE_XXXS;
            assert_eq!(two.height, expected_two, "{size:?}");
        }
        // Multiple rows in a RowList column lay out with zero problems.
        let list = column(
            Kind::RowList,
            [
                ListRow::opens("One", Msg::Open).into_part(),
                ListRow::opens(RowName::code("two.rs"), Msg::Open).into_part(),
            ],
        );
        let view = stages(Vec::<Part<'_, Msg>>::new(), list);
        assert_eq!(view.problems(&renderer(), Size::new(340.0, 200.0)), []);
    }
}
