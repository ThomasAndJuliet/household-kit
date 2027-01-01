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
use super::part::{Insets, announced, line, stacked};
use super::pressed::{Pressed, pressed};
use super::{
    Beside, Extent, Figures, Gauge, Icon, IntoPart, Kind, Label, Leaf, Level, Mistake, Outcome,
    Part, Reason, Tally, TextStyle, TipText, Value, leaf,
};
use crate::forward::untold;
use crate::menu_parts::{RowContour, row_paint};
use crate::pressable::{Standing, State};
use crate::spacing::{SPACE_XXS, toggle_height};
use cosmic::Element;
use cosmic::Theme;
use cosmic::iced::Padding;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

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

/// Pieces of information not drawn on screen at the button's laid-out width
/// (cut words, an undrawn gauge value, an icon's own words), collected from
/// [`ReadOnly`] parts into the button's unified tooltip.
#[derive(Default)]
struct ButtonTip {
    hidden: Vec<String>,
}

impl ButtonTip {
    fn push(&mut self, text: &str) {
        if !text.trim().is_empty() && !self.hidden.iter().any(|existing| existing == text) {
            self.hidden.push(text.to_owned());
        }
    }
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

    fn into_part<Message: 'a>(
        self,
        disabled: bool,
        tip: &Rc<RefCell<ButtonTip>>,
    ) -> Part<'a, Message> {
        match self.0 {
            ReadOnlyKind::Text(text) => {
                let words = text.to_string();
                let slot = Rc::clone(tip);
                Lines::new(text, TextStyle::Interface)
                    .untold()
                    .no_tip()
                    .shrinks_to(Extent::characters(1))
                    .telling_in(move |_, width, _| {
                        if TextStyle::Interface.is_cut_in(&words, width, 1) {
                            slot.borrow_mut().push(&words);
                        }
                        None
                    })
            }
            ReadOnlyKind::Label(label) => {
                let one_line = label.is_one_line();
                let probe = label.clone();
                let slot = Rc::clone(tip);
                let part: Part<'a, Message> = if one_line {
                    label.shrinks_to(Extent::characters(1))
                } else {
                    label.into_part()
                };
                part.telling_in(move |level, width, _| {
                    if let Some(words) = Leaf::<Message>::tip(&probe, level, width, None)
                        .as_ref()
                        .and_then(TipText::words)
                    {
                        slot.borrow_mut().push(words);
                    }
                    None
                })
            }
            ReadOnlyKind::Icon(icon) => {
                let icon_words = icon.says();
                let slot = Rc::clone(tip);
                leaf(InfoIcon(icon)).telling_in(move |_, _, _| {
                    if let Some(words) = &icon_words {
                        slot.borrow_mut().push(words);
                    }
                    None
                })
            }
            ReadOnlyKind::Gauge(gauge) => {
                let gauge = if disabled {
                    gauge.in_holders_colour()
                } else {
                    gauge
                };
                let slot = Rc::clone(tip);
                gauge.into_part_reporting(move |value_tip| {
                    slot.borrow_mut().push(value_tip);
                })
            }
            ReadOnlyKind::Figures(figures) => figures.into_part(false, disabled),
            ReadOnlyKind::Tally(tally) => tally.into_part(disabled),
            ReadOnlyKind::Outcome(outcome) => {
                let probe = outcome.clone();
                let slot = Rc::clone(tip);
                outcome_part(outcome, disabled, false)
                    .shrinks_to(Extent::characters(1))
                    .telling_in(move |level, width, _| {
                        if !probe.is_blank() && probe.is_cut_in(level, width) {
                            slot.borrow_mut().push(probe.words());
                        }
                        None
                    })
            }
            ReadOnlyKind::Row(kind, items) => line(
                kind,
                items.into_iter().map(|item| item.into_part(disabled, tip)),
            ),
            ReadOnlyKind::Column(kind, items) => stacked(
                kind.gap(),
                items.into_iter().map(|item| item.into_part(disabled, tip)),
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
        let button_tip = Rc::new(RefCell::new(ButtonTip::default()));
        // The button speaks all read-only content once through its own
        // Role::Button label, so inner parts (including Gauge's Role::Meter)
        // are untold.
        let content = announced(self.content.into_part(disabled, &button_tip), untold);
        let look = |state: State, theme: &Theme| {
            row_paint(false, false, RowContour::Rounded, state, theme)
        };
        let press = Pressed::new(name, self.message, look)
            .standing(Standing::Opens(self.open))
            .disabled(self.reason.clone());
        let wrapped = match self.height {
            HeightForm::Standard => pressed(content, Kind::DenseRow, press),
            HeightForm::Compact => pressed(
                content,
                Insets::new(Padding::from([0.0, SPACE_XXS]), Some(toggle_height())),
                press,
            ),
            HeightForm::Card => pressed(content, Kind::Notice, press),
        };
        let own_tip = self.tip;
        let reason = self.reason;
        wrapped.telling_in(move |_, _, said| {
            let recorded = std::mem::take(&mut *button_tip.borrow_mut());
            let mut lines: Vec<&str> = Vec::new();
            if let Some(tip) = own_tip.as_deref() {
                lines.push(tip);
            }
            if let Some(said) = said.as_ref().and_then(TipText::words)
                && !lines.contains(&said)
            {
                lines.push(said);
            }
            for hidden in &recorded.hidden {
                if !lines.contains(&hidden.as_str()) {
                    lines.push(hidden.as_str());
                }
            }
            if let Some(why) = reason.words()
                && !lines.contains(&why)
            {
                lines.push(why);
            }
            Some(TipText::lines(lines.into_iter().map(Some)))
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

    // Long words in a narrow information button shrink and end in "…", with
    // the full words in the button's tip after the caller's tip; a gauge's
    // value is in the button's tip whenever it is not drawn (plain ring, bar,
    // or narrow value_beside at ring, edge and Alt+H); and an icon alone
    // without .tip() uses its own words.
    #[test]
    fn long_words_in_narrow_button_end_in_ellipsis_and_tip_has_them_whole() {
        use cosmic::iced::Rectangle;
        use cosmic::iced::keyboard::{self, Key, Modifiers};

        let pixels_in = |rgba: &[u8], room: Size, rect: Rectangle| -> Vec<u8> {
            let w = room.width as usize;
            let x0 = (rect.x.max(0.0) as usize).min(w);
            let x1 = ((rect.x + rect.width).ceil().max(0.0) as usize).min(w);
            let h = room.height as usize;
            let y0 = (rect.y.max(0.0) as usize).min(h);
            let y1 = ((rect.y + rect.height).ceil().max(0.0) as usize).min(h);
            let mut out = Vec::new();
            for y in y0..y1 {
                let start = (y * w + x0) * 4;
                let end = (y * w + x1) * 4;
                out.extend_from_slice(&rgba[start..end]);
            }
            out
        };

        const LONG_WORDS: &str = "Reading tones.rs and checking every single contrast ratio";
        let renderer = renderer();
        let narrow_room = Size::new(140.0, 140.0);
        let wide_room = Size::new(480.0, 140.0);

        // Narrow room: fits with no problems, shrinks to <= 140 px, and cuts text.
        let narrow_part = || {
            InformationButton::new(LONG_WORDS, false, 1_u8)
                .tip("Show activity")
                .named("btn")
        };
        let narrow_view = stages(Vec::<Part<'_, u8>>::new(), narrow_part());
        assert_eq!(narrow_view.problems(&renderer, narrow_room), []);
        let narrow_box = named(&narrow_view.shown(&renderer, narrow_room).boxes(), "btn");
        assert!(
            narrow_box.width <= narrow_room.width,
            "narrow button must shrink: {narrow_box:?}"
        );
        let inner_width = narrow_box.width - Kind::DenseRow.inset().x();
        assert!(
            TextStyle::Interface.is_cut_in(LONG_WORDS, inner_width, 1),
            "long words must be cut with ellipsis at inner width {inner_width}"
        );

        // Hover tip on narrow button with NO caller tip shows the cut words;
        // on wide button with NO caller tip there is no tip.
        let hover_state = |room: Size, part_fn: &dyn Fn() -> Part<'static, u8>| {
            let view = || -> Element<'static, u8> {
                stages(Vec::<Part<'static, u8>>::new(), part_fn()).into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            window.point(&view, Point::new(20.0, 16.0));
            window.wait(&view);
            (window.informing(), window.drawn(&view))
        };
        let no_tip_long = || InformationButton::new(LONG_WORDS, false, 1_u8).into_part();
        let (wide_info, _) = hover_state(wide_room, &no_tip_long);
        assert!(
            wide_info.is_none(),
            "uncut words without .tip() need no tip"
        );
        let (narrow_info, _) = hover_state(narrow_room, &no_tip_long);
        assert!(
            narrow_info.is_some(),
            "cut words must appear in the button's tip"
        );

        // With caller's .tip("Show activity"), the narrow hover card matches a
        // button whose explicit tip is "Show activity\n<full words>" and
        // differs from one with only "Show activity".
        let tip_card = |part_fn: &dyn Fn() -> Part<'static, u8>| {
            let (_, px) = hover_state(Size::new(360.0, 160.0), part_fn);
            pixels_in(
                &px,
                Size::new(360.0, 160.0),
                Rectangle::new(Point::new(0.0, 36.0), Size::new(360.0, 120.0)),
            )
        };
        let cut_with_tip = || {
            InformationButton::new(LONG_WORDS, false, 1_u8)
                .tip("Show activity")
                .caps_at(super::super::measures::RAIL)
        };
        let expected_tip = || {
            InformationButton::new("Reading", false, 1_u8)
                .tip(format!("Show activity\n{LONG_WORDS}"))
                .caps_at(super::super::measures::RAIL)
        };
        let caller_only_tip = || {
            InformationButton::new("Reading", false, 1_u8)
                .tip("Show activity")
                .caps_at(super::super::measures::RAIL)
        };
        assert_eq!(
            tip_card(&cut_with_tip),
            tip_card(&expected_tip),
            "narrow button tip must hold caller tip followed by full cut words"
        );
        assert_ne!(tip_card(&cut_with_tip), tip_card(&caller_only_tip));

        // Gauge value in tip: plain ring always includes it; value_beside
        // includes it when narrow (on ring, button edge, and Alt+H) and omits
        // it when wide.
        let share = Share::of(62.0, 100.0).expect("share");
        let plain_ring =
            move || InformationButton::new(Gauge::ring(share, "Context"), false, 1_u8).into_part();
        let mut window = Mounted::new(Size::new(200.0, 120.0));
        let plain_view = move || -> Element<'static, u8> {
            stages(Vec::<Part<'static, u8>>::new(), plain_ring()).into()
        };
        window.frame(&plain_view, Instant::now());
        window.point(&plain_view, Point::new(16.0, 16.0));
        window.wait(&plain_view);
        assert!(
            window.informing().is_some(),
            "plain ring button must show gauge value in tip"
        );

        let beside_view = move || -> Element<'static, u8> {
            stages(
                Vec::<Part<'static, u8>>::new(),
                InformationButton::new(Gauge::ring(share, "Context").value_beside(), false, 1_u8)
                    .into_part(),
            )
            .into()
        };
        // Wide: value is drawn beside ring, so without .tip() no tip shows.
        let mut wide_w = Mounted::new(Size::new(160.0, 120.0));
        wide_w.frame(&beside_view, Instant::now());
        wide_w.point(&beside_view, Point::new(18.0, 16.0));
        wide_w.wait(&beside_view);
        assert!(
            wide_w.informing().is_none(),
            "wide value_beside already draws the value"
        );
        // Narrow: value is dropped; ring, button edge and Alt+H all get the
        // button's one tip with the value.
        let mut narrow_w = Mounted::new(Size::new(40.0, 120.0));
        narrow_w.frame(&beside_view, Instant::now());
        narrow_w.point(&beside_view, Point::new(18.0, 16.0));
        let src_ring = narrow_w.hovered();
        narrow_w.point(&beside_view, Point::new(2.0, 16.0));
        let src_edge = narrow_w.hovered();
        assert!(src_ring.is_some());
        assert_eq!(
            src_ring, src_edge,
            "ring must not shadow the button's unified tip"
        );
        narrow_w.wait(&beside_view);
        assert!(
            narrow_w.informing().is_some(),
            "narrow value_beside button edge must show gauge value in tip"
        );
        // Alt+H with keyboard focus shows the same button tip.
        let mut kb_w = Mounted::new(Size::new(40.0, 120.0));
        kb_w.frame(&beside_view, Instant::now());
        assert!(kb_w.tab(&beside_view, false).is_some());
        let alt_h = cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("h".into()),
            modified_key: Key::Character("h".into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: Modifiers::ALT,
            text: None,
            repeat: false,
        });
        kb_w.send(&beside_view, &[alt_h]);
        assert!(
            kb_w.informing().is_some(),
            "Alt+H on narrow value_beside button must show gauge value"
        );

        // Icon alone without .tip() uses the icon's own words as its tooltip.
        let icon_view = || -> Element<'static, u8> {
            stages(
                Vec::<Part<'static, u8>>::new(),
                InformationButton::new(Icon::new(sample_icon(), "Files"), false, 1_u8).into_part(),
            )
            .into()
        };
        let mut icon_w = Mounted::new(Size::new(120.0, 120.0));
        icon_w.frame(&icon_view, Instant::now());
        icon_w.point(&icon_view, Point::new(18.0, 16.0));
        icon_w.wait(&icon_view);
        assert!(
            icon_w.informing().is_some(),
            "icon-only button without .tip() must use the icon's own words"
        );

        // Standard and compact heights follow the line at 14, 16 and 18 px.
        for size in super::super::InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let std_v = stages(
                Vec::<Part<'_, u8>>::new(),
                InformationButton::new("Reading", false, 1_u8).named("b"),
            );
            let cmp_v = stages(
                Vec::<Part<'_, u8>>::new(),
                InformationButton::new("Reading", false, 1_u8)
                    .compact()
                    .named("b"),
            );
            assert_eq!(
                named(&std_v.shown(&renderer, wide_room).boxes(), "b").height,
                control_height(),
                "{size:?}"
            );
            assert_eq!(
                named(&cmp_v.shown(&renderer, wide_room).boxes(), "b").height,
                toggle_height(),
                "{size:?}"
            );
        }
    }

    // A disabled information button draws its gauge in the holder's faded
    // neutral ink, with no accent, warning or failure colour of its own.
    #[test]
    fn disabled_gauge_has_no_colour_of_its_own() {
        let max_chroma = |rgba: &[u8]| -> u8 {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .map(|px| px[0].max(px[1]).max(px[2]) - px[0].min(px[1]).min(px[2]))
                .max()
                .unwrap_or(0)
        };
        let render = |percent: f64, is_bar: bool, disabled: bool| -> Vec<u8> {
            let share = Share::of(percent, 100.0).expect("share");
            let room = Size::new(140.0, 40.0);
            let view = move || -> Element<'static, u8> {
                let gauge = if is_bar {
                    Gauge::bar(share, "Limit")
                } else {
                    Gauge::ring(share, "Context").value_beside()
                };
                let mut btn = InformationButton::new(gauge, false, 1_u8);
                if disabled {
                    btn = btn.disabled("Idle");
                }
                stages(Vec::<Part<'static, u8>>::new(), btn.into_part()).into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            window.drawn(&view)
        };

        // Enabled 95 % ring and bar clearly carry failure colour.
        assert!(
            max_chroma(&render(95.0, false, false)) > 60,
            "enabled 95 % ring should be coloured"
        );
        assert!(
            max_chroma(&render(95.0, true, false)) > 60,
            "enabled 95 % bar should be coloured"
        );

        // Disabled gauges at every threshold (accent, warning, failure) have
        // no colour of their own.
        for percent in [62.0, 75.0, 95.0] {
            for is_bar in [false, true] {
                let chroma = max_chroma(&render(percent, is_bar, true));
                assert!(
                    chroma <= 4,
                    "disabled gauge ({percent} %, bar={is_bar}) kept colour: max chroma {chroma}"
                );
            }
        }
    }

    // Every read-only part inside an InformationButton (including gauges and
    // labelled icons) is told once, by the button itself.
    #[cfg(feature = "a11y")]
    #[test]
    fn each_part_in_information_button_is_told_once() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::Role;

        let share = Share::of(62.0, 100.0).expect("share");
        let cases: Vec<(&str, ReadOnly<'static>)> = vec![
            (
                "ring gauge",
                Gauge::ring(share, "Context").value_beside().into(),
            ),
            ("bar gauge", Gauge::bar(share, "Weekly limit").into()),
            ("icon", Icon::new(sample_icon(), "Files").into()),
            (
                "label with named icon",
                Label::new("Files")
                    .icon(Icon::new(sample_icon(), "Folder"))
                    .into(),
            ),
            ("text", "Reading tones.rs".into()),
        ];

        for (case, content) in cases {
            let mut element: Element<'_, u8> = stages(
                Vec::<Part<'_, u8>>::new(),
                InformationButton::new(content, false, 1_u8).into_part(),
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
            let nodes: Vec<_> = told
                .root()
                .iter()
                .chain(told.children())
                .map(|n| n.node().clone())
                .collect();
            assert_eq!(
                nodes.len(),
                1,
                "{case}: expected one a11y node (Role::Button), got {nodes:?}"
            );
            assert_eq!(nodes[0].role(), Role::Button, "{case}");
        }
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

        static ALL_DONE: std::sync::LazyLock<Vec<PlanStep<'static>>> =
            std::sync::LazyLock::new(|| {
                vec![
                    PlanStep::done("List the six row builders"),
                    PlanStep::done("Agree the shared row's parts"),
                    PlanStep::done("Write the row's stage list"),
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
                        InformationButton::new(
                            "Reading tones.rs and checking every contrast",
                            false,
                            2,
                        )
                        .tip("Current activity")
                        .caps_at(super::super::measures::FIELD_LABEL),
                        InformationButton::new(
                            Gauge::ring(share(62.0), "Context").value_beside(),
                            true,
                            3,
                        )
                        .tip("Context usage")
                        .into(),
                        InformationButton::new(
                            Gauge::ring(share(95.0), "Context").value_beside(),
                            false,
                            4,
                        )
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
                let plan_done = frame(
                    Kind::Card,
                    column(
                        Kind::GroupRelated,
                        [
                            Label::new("Plan steps — closed (all done, same height)").into(),
                            PlanSteps::new(&ALL_DONE, false, 12).into(),
                        ],
                    )
                    .grows(),
                )
                .grows();
                let right_col = column(
                    Kind::GroupRelated,
                    [plan_closed, plan_open, plan_narrow, plan_done],
                )
                .grows();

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
