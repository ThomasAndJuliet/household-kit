// SPDX-License-Identifier: GPL-3.0-only

//! An information button ([`InformationButton`]): sums something up and, when
//! pressed, opens or closes the fuller account (section 7.4 of the widgets
//! design).
//!
//! - **Read-only content**: its content is a [`ReadOnly`], which can be made
//!   from text, a [`Label`], an [`Icon`], a [`Gauge`], [`Figures`], [`Tally`],
//!   [`Outcome`], or a row or column of these, and never from an interactive
//!   control.
//! - **Three heights**: Standard (`control_height()`, 32 px at 14),
//!   [`compact`](InformationButton::compact) (`toggle_height()`, 26 px at 14),
//!   and [`card`](InformationButton::card) (hugs multi-line content with
//!   `SPACE_XXS` / `SPACE_XS` padding).
//! - **Look**: no fill at rest (even while open), neutral hover and press
//!   washes (`row_paint`), `radius_s` corners, and the shared 1 px focus
//!   outline from [`Pressable`](crate::pressable::Pressable).
//! - **Assistive technology**: exposed as `Role::Button` with `expanded` set
//!   to `open`.

use super::figures::outcome_part;
use super::label::Lines;
use super::part::{line, stacked};
use super::pressed::{Pressed, pressed, pressed_sized};
use super::{
    Beside, Figures, Gauge, Icon, IntoPart, Kind, Label, Leaf, Level, Mistake, Outcome, Part,
    Reason, Tally, TextStyle, TipText, Value, leaf,
};
use crate::menu_parts::{RowContour, row_paint};
use crate::pressable::{Standing, State};
use crate::spacing::{SPACE_XXS, toggle_height};
use cosmic::Element;
use cosmic::Theme;
use cosmic::iced::Padding;
use std::borrow::Cow;

/// Read-only content that may stand inside an [`InformationButton`]: text,
/// an [`Icon`], a [`Gauge`], a [`Label`], [`Figures`], [`Tally`], [`Outcome`],
/// or a row or column of these, and never a control.
///
/// A button or other control cannot be placed inside a [`ReadOnly`]:
///
/// ```compile_fail,E0277
/// use household_widgets::view::{ActionButton, ReadOnly};
///
/// let _: ReadOnly<'_> = ActionButton::primary("Save", ()).into();
/// ```
#[derive(Clone, Debug)]
pub struct ReadOnly<'a>(ReadOnlyKind<'a>);

#[derive(Clone, Debug)]
enum ReadOnlyKind<'a> {
    Text(Cow<'a, str>),
    Label(Label<'a>),
    Icon(Icon),
    Gauge(Gauge<'a>),
    Figures(Figures<'a>),
    Tally(Tally),
    Outcome(Outcome<'a>),
    Row(Kind, Vec<ReadOnly<'a>>),
    Column(Kind, Vec<ReadOnly<'a>>),
}

impl<'a> ReadOnly<'a> {
    /// Single-line interface text.
    pub fn text(words: impl Into<Cow<'a, str>>) -> Self {
        Self(ReadOnlyKind::Text(words.into()))
    }

    /// A [`Label`] (such as a title and description in a card-height button).
    pub fn label(label: Label<'a>) -> Self {
        Self(ReadOnlyKind::Label(label))
    }

    /// A line-sized (20 px at 14) information [`Icon`], with any mark or count.
    pub fn icon(icon: Icon) -> Self {
        Self(ReadOnlyKind::Icon(icon))
    }

    /// A [`Gauge`] (ring or bar).
    pub fn gauge(gauge: Gauge<'a>) -> Self {
        Self(ReadOnlyKind::Gauge(gauge))
    }

    /// Read-only parts beside one another, `kind`'s gap apart.
    pub fn row(kind: Kind, items: impl IntoIterator<Item = ReadOnly<'a>>) -> Self {
        Self(ReadOnlyKind::Row(kind, items.into_iter().collect()))
    }

    /// Read-only parts stacked one under another, `kind`'s gap apart.
    pub fn column(kind: Kind, items: impl IntoIterator<Item = ReadOnly<'a>>) -> Self {
        Self(ReadOnlyKind::Column(kind, items.into_iter().collect()))
    }

    fn a11y_words(&self) -> String {
        match &self.0 {
            ReadOnlyKind::Text(text) => text.to_string(),
            ReadOnlyKind::Label(label) => label.a11y_words(),
            ReadOnlyKind::Icon(icon) => icon.says().unwrap_or_default(),
            ReadOnlyKind::Gauge(gauge) => {
                let label = gauge.share().label();
                if gauge.name().trim().is_empty() {
                    label
                } else {
                    format!("{}, {label}", gauge.name())
                }
            }
            ReadOnlyKind::Figures(figures) => figures.a11y_words(),
            ReadOnlyKind::Tally(tally) => tally.a11y_words(),
            ReadOnlyKind::Outcome(outcome) => outcome.a11y_words(),
            ReadOnlyKind::Row(_, items) | ReadOnlyKind::Column(_, items) => items
                .iter()
                .map(Self::a11y_words)
                .filter(|s| !s.trim().is_empty())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    fn into_part<Message: 'a>(self, disabled: bool) -> Part<'a, Message> {
        match self.0 {
            ReadOnlyKind::Text(text) => Lines::new(text, TextStyle::Interface)
                .untold()
                .no_tip()
                .into(),
            ReadOnlyKind::Label(label) => label.into_part().telling(|_| None),
            ReadOnlyKind::Icon(icon) => leaf(InfoIcon(icon)),
            ReadOnlyKind::Gauge(gauge) => gauge.into_part().telling(|_| None),
            ReadOnlyKind::Figures(figures) => figures.into_part(false, disabled),
            ReadOnlyKind::Tally(tally) => tally.into_part(disabled),
            ReadOnlyKind::Outcome(outcome) => outcome_part(outcome, disabled, false),
            ReadOnlyKind::Row(kind, items) => {
                line(kind, items.into_iter().map(|item| item.into_part(disabled)))
            }
            ReadOnlyKind::Column(kind, items) => stacked(
                kind.gap(),
                items.into_iter().map(|item| item.into_part(disabled)),
            ),
        }
    }
}

impl<'a> From<&'a str> for ReadOnly<'a> {
    fn from(text: &'a str) -> Self {
        Self::text(text)
    }
}

impl From<String> for ReadOnly<'_> {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl<'a> From<Cow<'a, str>> for ReadOnly<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::text(text)
    }
}

impl<'a> From<Label<'a>> for ReadOnly<'a> {
    fn from(label: Label<'a>) -> Self {
        Self::label(label)
    }
}

impl From<Icon> for ReadOnly<'_> {
    fn from(icon: Icon) -> Self {
        Self::icon(icon)
    }
}

impl<'a> From<Gauge<'a>> for ReadOnly<'a> {
    fn from(gauge: Gauge<'a>) -> Self {
        Self::gauge(gauge)
    }
}

impl<'a> From<Figures<'a>> for ReadOnly<'a> {
    fn from(figures: Figures<'a>) -> Self {
        Self(ReadOnlyKind::Figures(figures))
    }
}

impl From<Tally> for ReadOnly<'_> {
    fn from(tally: Tally) -> Self {
        Self(ReadOnlyKind::Tally(tally))
    }
}

impl<'a> From<Outcome<'a>> for ReadOnly<'a> {
    fn from(outcome: Outcome<'a>) -> Self {
        Self(ReadOnlyKind::Outcome(outcome))
    }
}

/// Line-sized (20 px at 14) information icon, untold because the enclosing
/// [`InformationButton`] speaks its name and owns its tooltip.
#[derive(Clone, Debug, Value)]
struct InfoIcon(Icon);

impl<'a, Message: 'a> Leaf<'a, Message> for InfoIcon {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.0.draw(TextStyle::Interface.line_sized(), form)
    }

    fn forms(&self) -> &'static [Level] {
        self.0.forms()
    }

    fn tip(&self, _: Level, _: f32, _: Option<TipText>) -> Option<TipText> {
        None
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        self.0.mistake().into_iter().collect()
    }
}

/// Which of the three height forms an [`InformationButton`] takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum HeightForm {
    /// `control_height()` (32 px at 14), `SPACE_XXS` side padding.
    #[default]
    Standard,
    /// `toggle_height()` (26 px at 14), `SPACE_XXS` side padding.
    Compact,
    /// Hugs multi-line content, `SPACE_XXS` vertical and `SPACE_XS` horizontal
    /// padding.
    Card,
}

/// A button around read-only content that opens and closes a fuller account.
///
/// While `open` is true it looks the same as when closed, and assistive
/// technology is told `"expanded"`.
///
/// ```
/// use household_widgets::view::{Gauge, InformationButton, Part, Share};
///
/// #[derive(Clone)]
/// enum Message {
///     ToggleContext,
/// }
///
/// fn context_button<'a>(used: f64, total: f64, open: bool) -> Option<Part<'a, Message>> {
///     let gauge = Gauge::ring(Share::of(used, total)?, "Context used").value_beside();
///     Some(
///         InformationButton::new(gauge, open, Message::ToggleContext)
///             .tip("Show context usage")
///             .into(),
///     )
/// }
/// ```
///
/// A control such as an [`ActionButton`](super::ActionButton) cannot be put
/// inside an [`InformationButton`]:
///
/// ```compile_fail,E0277
/// use household_widgets::view::{ActionButton, InformationButton};
///
/// let _ = InformationButton::new(ActionButton::primary("Save", ()), false, ());
/// ```
#[derive(Clone, Debug)]
pub struct InformationButton<'a, Message> {
    content: ReadOnly<'a>,
    open: bool,
    message: Message,
    tip: Option<String>,
    called: Option<String>,
    height: HeightForm,
    reason: Reason,
}

impl<'a, Message> InformationButton<'a, Message> {
    /// An information button at standard height (`control_height()`), showing
    /// read-only `content`, currently `open`, sending `message` when pressed.
    pub fn new(content: impl Into<ReadOnly<'a>>, open: bool, message: Message) -> Self {
        Self {
            content: content.into(),
            open,
            message,
            tip: None,
            called: None,
            height: HeightForm::Standard,
            reason: Reason::default(),
        }
    }

    /// Sets the button's tooltip words.
    pub fn tip(mut self, words: impl Into<String>) -> Self {
        let words = words.into();
        self.tip = (!words.trim().is_empty()).then_some(words);
        self
    }

    /// Sets an explicit assistive-technology name in place of deriving one
    /// from the content.
    pub fn called(mut self, name: impl Into<String>) -> Self {
        self.called = Some(name.into());
        self
    }

    /// Compact strip height (`toggle_height()`, 26 px at 14).
    pub fn compact(mut self) -> Self {
        self.height = HeightForm::Compact;
        self
    }

    /// Card form: hugs multi-line read-only content with `SPACE_XXS` above and
    /// below and `SPACE_XS` at the sides.
    pub fn card(mut self) -> Self {
        self.height = HeightForm::Card;
        self
    }

    /// The button cannot be pressed now, for `reason`, which its tooltip says.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for InformationButton<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let disabled = self.reason.disables();
        let name = self.called.unwrap_or_else(|| {
            let from_content = self.content.a11y_words();
            if !from_content.trim().is_empty() {
                from_content
            } else {
                self.tip.clone().unwrap_or_default()
            }
        });
        let content = self.content.into_part(disabled);
        let look = |state: State, theme: &Theme| {
            row_paint(false, false, RowContour::Rounded, state, theme)
        };
        let press = Pressed::new(name, self.message, look)
            .standing(Standing::Opens(self.open))
            .disabled(self.reason.clone());
        let wrapped = match self.height {
            HeightForm::Standard => pressed(content, Kind::DenseRow, press),
            HeightForm::Compact => pressed_sized(
                content,
                Padding::from([0.0, SPACE_XXS]),
                Some(toggle_height()),
                press,
            ),
            HeightForm::Card => pressed(content, Kind::Notice, press),
        };
        let own_tip = self.tip;
        let reason = self.reason;
        wrapped.telling(move |said| {
            Some(TipText::lines([
                own_tip.as_deref(),
                said.as_ref().and_then(TipText::words),
                reason.words(),
            ]))
        })
    }
}

impl<'a, Message: Clone + 'a> From<InformationButton<'a, Message>> for Part<'a, Message> {
    fn from(button: InformationButton<'a, Message>) -> Self {
        button.into_part()
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::named;
    use super::super::{
        ActionButton, Mark, NothingYet, PlanStep, PlanSteps, Share, check, column, frame, row,
        stages,
    };
    use super::*;
    use crate::spacing::{control_height, toggle_height};
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::{Point, Size, mouse};
    use cosmic::widget::icon;
    use std::num::NonZeroU32;
    use std::time::Instant;

    fn sample_icon() -> icon::Handle {
        icon::from_svg_bytes(
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="2" y="3" width="12" height="10" rx="2" fill="#000"/></svg>"##
                .as_slice(),
        )
        .symbolic(true)
    }

    #[test]
    fn the_information_button_leaves_may_be_kept_by_value() {
        let renderer = renderer();
        let counted = Icon::new(sample_icon(), "Files").mark(Mark::count(
            NonZeroU32::new(9).expect("non-zero"),
            "9 attached",
        ));
        assert_eq!(check::<(), _>(&InfoIcon(counted), &renderer), []);
    }

    // Standard is control_height (32), Compact is toggle_height (26), and Card
    // hugs multi-line content.
    #[test]
    fn three_heights_standard_compact_and_card() {
        let renderer = renderer();
        let room = Size::new(300.0, 120.0);
        let measure = |part: Part<'_, u8>| {
            let view = stages(Vec::<Part<'_, u8>>::new(), part);
            assert_eq!(view.problems(&renderer, room), []);
            named(&view.shown(&renderer, room).boxes(), "btn")
        };

        let std_box = measure(
            InformationButton::new("Reading tones.rs", false, 1_u8)
                .tip("Show activity")
                .named("btn"),
        );
        let cmp_box = measure(
            InformationButton::new("Reading tones.rs", false, 1_u8)
                .compact()
                .tip("Show activity")
                .named("btn"),
        );
        let card_box = measure(
            InformationButton::new(
                ReadOnly::row(
                    Kind::DenseRow,
                    [
                        ReadOnly::icon(Icon::silent(sample_icon())),
                        ReadOnly::label(
                            Label::new("Codebase Researcher")
                                .description("Running… · Reading button.rs"),
                        ),
                    ],
                ),
                false,
                1_u8,
            )
            .card()
            .tip("Open agent thread")
            .named("btn"),
        );

        assert_eq!(std_box.height, control_height());
        assert_eq!(cmp_box.height, toggle_height());
        assert!(
            card_box.height > control_height(),
            "card hugs multi-line content: {card_box:?}"
        );
    }

    // Pressing sends the message; disabled sends nothing; while open the button
    // looks identical to closed.
    #[test]
    fn press_sends_message_and_open_looks_identical_to_closed() {
        let room = Size::new(160.0, 48.0);
        let draw_state = |open: bool| -> Vec<u8> {
            let view = move || -> Element<'static, u8> {
                let gauge =
                    Gauge::ring(Share::of(62.0, 100.0).expect("share"), "Context").value_beside();
                stages(
                    Vec::<Part<'static, u8>>::new(),
                    InformationButton::new(gauge, open, 4_u8)
                        .tip("Show context usage")
                        .into_part(),
                )
                .into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            window.drawn(&view)
        };
        assert_eq!(
            draw_state(false),
            draw_state(true),
            "open information button must look identical to closed"
        );

        let enabled_view = || -> Element<'static, u8> {
            stages(
                Vec::<Part<'static, u8>>::new(),
                InformationButton::new("Reading tones.rs", false, 9_u8)
                    .tip("Show activity")
                    .into_part(),
            )
            .into()
        };
        let mut window = Mounted::new(room);
        window.frame(&enabled_view, Instant::now());
        assert_eq!(
            window.press(&enabled_view, Point::new(40.0, 16.0), mouse::Button::Left),
            [9]
        );

        let disabled_view = || -> Element<'static, u8> {
            stages(
                Vec::<Part<'static, u8>>::new(),
                InformationButton::new("Reading tones.rs", false, 9_u8)
                    .disabled("No active run")
                    .into_part(),
            )
            .into()
        };
        let mut window = Mounted::new(room);
        window.frame(&disabled_view, Instant::now());
        assert!(
            window
                .press(&disabled_view, Point::new(40.0, 16.0), mouse::Button::Left)
                .is_empty()
        );
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_is_told_expanded_state() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::Role;

        let inspect = |open: bool| {
            let gauge =
                Gauge::ring(Share::of(62.0, 100.0).expect("share"), "Context").value_beside();
            let mut element: Element<'_, u8> = stages(
                Vec::<Part<'_, u8>>::new(),
                InformationButton::new(gauge, open, 1_u8)
                    .tip("Show context usage")
                    .into_part(),
            )
            .into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 48.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            let told = element.as_widget().a11y_nodes(
                Layout::new(&node),
                &tree,
                mouse::Cursor::Unavailable,
            );
            told.root()
                .iter()
                .chain(told.children())
                .map(|n| n.node().clone())
                .collect::<Vec<_>>()
        };

        let closed = inspect(false);
        let closed_btn = closed
            .iter()
            .find(|n| n.role() == Role::Button)
            .expect("button");
        assert_eq!(closed_btn.is_expanded(), Some(false));
        assert_eq!(closed_btn.label(), Some("Context, 62 %"));

        let open = inspect(true);
        let open_btn = open
            .iter()
            .find(|n| n.role() == Role::Button)
            .expect("button");
        assert_eq!(open_btn.is_expanded(), Some(true));
    }

    /// Renders light and dark evidence sheets of all four widgets (NothingYet,
    /// Gauge, PlanSteps, InformationButton) into `HOUSEHOLD_EVIDENCE_DIR`.
    #[test]
    #[ignore = "evidence render"]
    fn render_small_ones_2_evidence() {
        let dir = std::path::PathBuf::from(
            std::env::var("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR"),
        );
        std::fs::create_dir_all(&dir).expect("evidence dir");

        let folder_icon = || {
            icon::from_svg_bytes(
                br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1.5 3.5A1.5 1.5 0 0 1 3 2h3.1l1.4 1.5H13A1.5 1.5 0 0 1 14.5 5v7.5A1.5 1.5 0 0 1 13 14H3a1.5 1.5 0 0 1-1.5-1.5z" fill="#000"/></svg>"##
                    .as_slice(),
            )
            .symbolic(true)
        };
        let share = |p: f64| Share::of(p, 100.0).expect("share");

        static SEVEN: std::sync::LazyLock<Vec<PlanStep<'static>>> =
            std::sync::LazyLock::new(|| {
                vec![
                    PlanStep::done("List the six row builders"),
                    PlanStep::done("Agree the shared row's parts"),
                    PlanStep::under_way("Write the row's stage list"),
                    PlanStep::pending("Draw the row at 256, 340 and 480"),
                    PlanStep::pending("Move the lists to the row"),
                    PlanStep::pending("Compare with today's pictures"),
                    PlanStep::pending("Remove the six builders"),
                ]
            });
        static TWELVE: std::sync::LazyLock<Vec<PlanStep<'static>>> =
            std::sync::LazyLock::new(|| {
                vec![
                    PlanStep::done("Step 1"),
                    PlanStep::done("Step 2"),
                    PlanStep::done("Step 3"),
                    PlanStep::under_way("Step 4"),
                    PlanStep::pending("Step 5"),
                    PlanStep::pending("Step 6"),
                    PlanStep::pending("Step 7"),
                    PlanStep::pending("Step 8"),
                    PlanStep::pending("Step 9"),
                    PlanStep::pending("Step 10"),
                    PlanStep::pending("Step 11"),
                    PlanStep::pending("Step 12"),
                ]
            });

        let size = Size::new(920.0, 960.0);
        for (name, theme) in [
            ("light", cosmic::Theme::light()),
            ("dark", cosmic::Theme::dark()),
        ] {
            let make_view = move || -> Element<'static, u8> {
                let rings_by_value = row(
                    Kind::GroupRelated,
                    [0.0, 62.0, 75.0, 92.0, 95.0, 100.0]
                        .map(|p| Gauge::ring(share(p), "Context").value_beside().into_part()),
                );
                let rings_holder = row(
                    Kind::GroupRelated,
                    [0.0, 62.0, 75.0, 95.0].map(|p| {
                        Gauge::ring(share(p), "Context")
                            .value_beside()
                            .in_holders_colour()
                            .into_part()
                    }),
                );
                let bars = column(
                    Kind::RowList,
                    [0.0, 25.0, 50.0, 75.0, 95.0, 100.0]
                        .map(|p| Gauge::bar(share(p), "Weekly limit").into_part()),
                )
                .grows();
                let gauges_card = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new("Gauge — ring & bar").into(),
                            rings_by_value,
                            rings_holder,
                            bars,
                        ],
                    )
                    .grows(),
                )
                .grows();

                let counted = Icon::new(folder_icon(), "Files").mark(Mark::count(
                    NonZeroU32::new(9).expect("non-zero"),
                    "9 attached",
                ));
                let info_row_std = row(
                    Kind::GroupRelated,
                    [
                        InformationButton::new(counted.clone(), false, 1)
                            .tip("Attached files")
                            .into(),
                        InformationButton::new("Reading tones.rs", false, 2)
                            .tip("Current activity")
                            .into(),
                        InformationButton::new(
                            Gauge::ring(share(62.0), "Context").value_beside(),
                            true,
                            3,
                        )
                        .tip("Context usage")
                        .into(),
                        InformationButton::new("Reading tones.rs", false, 4)
                            .disabled("Idle")
                            .into(),
                    ],
                );
                let info_row_compact = row(
                    Kind::GroupRelated,
                    [
                        InformationButton::new(counted, false, 5)
                            .compact()
                            .tip("Attached files")
                            .into(),
                        InformationButton::new(
                            Gauge::ring(share(75.0), "Context")
                                .value_beside()
                                .in_holders_colour(),
                            false,
                            6,
                        )
                        .compact()
                        .tip("Context usage")
                        .into(),
                    ],
                );
                let info_card_btn = InformationButton::new(
                    ReadOnly::row(
                        Kind::DenseRow,
                        [
                            ReadOnly::icon(Icon::silent(folder_icon())),
                            ReadOnly::label(
                                Label::new("Codebase Researcher")
                                    .description("Running… · Reading button.rs"),
                            ),
                        ],
                    ),
                    false,
                    7,
                )
                .card()
                .tip("Open agent thread");
                let info_card = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new(
                                "Information button — Standard (focused first), Compact, Card",
                            )
                            .into(),
                            info_row_std,
                            info_row_compact,
                            info_card_btn.into(),
                        ],
                    )
                    .grows(),
                )
                .grows();

                let nothing_full = frame(
                    Kind::Card,
                    NothingYet::new(
                        folder_icon(),
                        "No machines yet",
                        "Add a machine to open terminals and run builds remotely.",
                    )
                    .action(ActionButton::primary("Add machine", 8))
                    .into_part(),
                )
                .grows();
                let nothing_tight = frame(
                    Kind::Card,
                    super::super::own_root(
                        Vec::<Part<'static, u8>>::new(),
                        NothingYet::new(
                            folder_icon(),
                            "No agents yet (low height)",
                            "The icon is dropped before any words are.",
                        )
                        .into_part()
                        .at(Level::Mild),
                    )
                    .grows(),
                )
                .grows();
                let left_col = column(
                    Kind::GroupRelated,
                    [gauges_card, info_card, nothing_full, nothing_tight],
                )
                .grows();

                let plan_closed = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new("Plan steps — closed (wide)").into(),
                            PlanSteps::new(&SEVEN, false, 9).into(),
                        ],
                    )
                    .grows(),
                )
                .grows();
                let plan_open = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new("Plan steps — open").into(),
                            PlanSteps::new(&SEVEN, true, 10).into(),
                        ],
                    )
                    .grows(),
                )
                .grows();
                let plan_narrow = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new("Plan steps — narrow (12 steps)").into(),
                            PlanSteps::new(&TWELVE, false, 11)
                                .caps_at(super::super::measures::FIELD_LABEL),
                        ],
                    )
                    .grows(),
                )
                .grows();
                let right_col =
                    column(Kind::GroupRelated, [plan_closed, plan_open, plan_narrow]).grows();

                let page = frame(
                    Kind::Page,
                    frame(
                        Kind::Panel,
                        super::super::row_top_aligned(Kind::GroupRelated, [left_col, right_col])
                            .grows(),
                    )
                    .grows(),
                )
                .grows();
                stages(Vec::<Part<'static, u8>>::new(), page).into()
            };
            let mut window = Mounted::new(size).under(theme);
            window.frame(&make_view, Instant::now());
            // Tab once so the first InformationButton shows its shared 1 px focus outline.
            window.tab(&make_view, false);
            window.frame(&make_view, Instant::now());
            let pixels = window.drawn(&make_view);
            let mut ppm =
                format!("P6\n{} {}\n255\n", size.width as u32, size.height as u32).into_bytes();
            for px in pixels.as_chunks::<4>().0 {
                ppm.extend_from_slice(&px[..3]);
            }
            std::fs::write(dir.join(format!("small-ones-2-{name}.ppm")), ppm)
                .expect("write small-ones-2 evidence");
        }
    }
}
