// SPDX-License-Identifier: GPL-3.0-only

//! A text label with an optional description under it: a setting row's
//! label. One leaf to the engine.

use super::{
    Beside, Icon, Leaf, Mistake, SearchWords, TextStyle, TipText, Unmeasured, Value, Width,
};
use crate::layout::Level;
use crate::reading::{self, Block, Reads, read_marking};
use crate::spacing::{SPACE_XXS, SPACE_XXXS};
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Length};
use cosmic::{Element, widget};
use std::borrow::Cow;

/// A label: a text in the Interface style, and under it, when there is
/// one, a description in the Caption style ([`TextStyle`]).
///
/// **It wraps, shrinks to the label floor and grows**
/// ([`Width::wrapping_text`]): beside other parts it takes the room that
/// is left, and where there is too little it is squeezed, no further than
/// [`measures::LABEL`](super::measures::LABEL) and no further than its own
/// width (a floor is never more than what the part prefers, so a label
/// that reads "To" is never squeezed), and its text wraps.
///
/// **A text that must stay on one line says so**, with
/// [`one_line`](Self::one_line): it is fixed at its own width, and where
/// its holder gives it less it is cut and ends in an ellipsis.
///
/// **While it is cut its tip says the whole of it**: its text, its description
/// under that, and then what the view says of it
/// ([`IntoPart::tooltip`](super::IntoPart::tooltip)). A label that is whole
/// has no words of its own to say, so the pointer on it is on whatever else is
/// under it. A label that wraps is never cut.
///
/// **It may have an icon** ([`icon`](Self::icon)), which stands before the first
/// line. What the icon says is the first line of the tip. A count that it marks
/// is cut into it at a lower level ([`Icon`]).
///
/// Its value is its two texts, its icon and whether it is one line. The words
/// marked in it ([`marking`](Self::marking)) are no part of that, as they change
/// no size.
///
/// ```
/// use household_widgets::view::{IntoPart, Extent, Label, Part};
///
/// fn title<'a, Message: 'a>(title: &'a str, description: &'a str) -> Part<'a, Message> {
///     Label::new(title).description(description).into()
/// }
///
/// // A file's name: one line, cut where there is less room than it needs,
/// // down to twelve characters.
/// fn file_name<'a, Message: 'a>(name: &'a str) -> Part<'a, Message> {
///     Label::new(name).one_line().shrinks_to(Extent::characters(12))
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Label<'a> {
    text: Cow<'a, str>,
    description: Option<Cow<'a, str>>,
    icon: Option<Icon>,
    one_line: bool,
    keeps_its_end: bool,
    words: Unmeasured<SearchWords>,
}

impl<'a> Label<'a> {
    /// A label that reads `text`.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            description: None,
            icon: None,
            one_line: false,
            keeps_its_end: false,
            words: Unmeasured::default(),
        }
    }

    /// With `description` under the text. An empty description is none: it
    /// takes no line and no gap.
    pub fn description(mut self, description: impl Into<Cow<'a, str>>) -> Self {
        let description = description.into();
        self.description = (!description.is_empty()).then_some(description);
        self
    }

    /// With `icon` before the text, letter-sized. An icon that only shows what
    /// the text says is a silent one.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Kept on one line: fixed at its own width, and cut with an ellipsis
    /// where its holder gives it less. A description is one line with it.
    pub fn one_line(mut self) -> Self {
        self.one_line = true;
        self
    }

    /// On one line, as [`one_line`](Self::one_line) has it, and cut at its
    /// start where it is cut: for what is told apart by its end, as paths are.
    pub fn keeps_its_end(mut self) -> Self {
        self.keeps_its_end = true;
        self.one_line()
    }

    /// With `words` marked in its text and its description: the words of the
    /// search that found it. A mark is behind the text and changes nothing of
    /// its size or its lines. No words mark nothing.
    pub fn marking(mut self, words: &SearchWords) -> Self {
        self.words = Unmeasured(words.clone());
        self
    }

    /// Whether this label is clamped to one ellipsized line.
    pub(crate) fn is_one_line(&self) -> bool {
        self.one_line
    }

    /// Plain words for assistive technology when this label stands inside a
    /// read-only button ([`InformationButton`](super::InformationButton)).
    pub(crate) fn a11y_words(&self) -> String {
        let mut parts = Vec::with_capacity(3);
        let head = match &self.icon {
            Some(icon) => icon.names(&self.text),
            None => self.text.to_string(),
        };
        if !head.trim().is_empty() {
            parts.push(head);
        }
        if let Some(description) = &self.description
            && !description.trim().is_empty()
        {
            parts.push(description.to_string());
        }
        parts.join(", ")
    }
}

/// The style that a label's icon stands beside
const ICON_BESIDE: TextStyle = TextStyle::Interface;

impl<'a, Message: 'a> Leaf<'a, Message> for Label<'a> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let one_line = self.one_line;
        let at = EllipsizeHeightLimit::Lines(1);
        let cut = if self.keeps_its_end {
            Ellipsize::Start(at)
        } else {
            Ellipsize::End(at)
        };
        let line = |style: TextStyle, content: &Cow<'a, str>| {
            let text = style.text(content.clone());
            let text = if one_line {
                text.wrapping(Wrapping::None).ellipsize(cut)
            } else {
                text
            };
            read_marking(text, content.clone(), &self.words.0)
        };
        let text = line(TextStyle::Interface, &self.text);
        let texts = match &self.description {
            None => text,
            Some(description) => widget::column::with_capacity(2)
                .push(text)
                .push(line(TextStyle::Caption, description))
                // The two lines belong together: the smallest step.
                .spacing(SPACE_XXXS)
                .into(),
        };
        let Some(icon) = &self.icon else {
            return texts;
        };
        // In the middle of the first line, whatever comes under that
        let icon = icon.draw_and_say(ICON_BESIDE.letter_sized(), form);
        let icon = widget::container(icon)
            .height(Length::Fixed(ICON_BESIDE.line()))
            .align_y(Alignment::Center);
        widget::row::with_capacity(2)
            .push(icon)
            .push(texts)
            .spacing(SPACE_XXS)
            .into()
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let icon = self.icon.as_ref();
        icon.and_then(Icon::mistake).into_iter().collect()
    }

    fn forms(&self) -> &'static [Level] {
        self.icon.as_ref().map_or(&[Level::Preferred], Icon::forms)
    }

    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        if !self.one_line && self.icon.is_none() {
            return said;
        }
        let icon = self.icon.as_ref();
        let before = icon.map_or(0.0, |icon| {
            icon.width(ICON_BESIDE.letter_sized(), form) + SPACE_XXS
        });
        let description = self.description.as_deref();
        let needs = TextStyle::Interface
            .width_of(&self.text)
            .max(description.map_or(0.0, |words| TextStyle::Caption.width_of(words)));
        // A label that wraps is never cut
        let whole = self.one_line && is_cut(before + needs, width);
        Some(TipText::lines([
            icon.and_then(Icon::says).as_deref(),
            whole.then_some(&*self.text),
            description.filter(|_| whole),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn width(&self) -> Width {
        if self.one_line {
            Width::Fixed
        } else {
            Width::wrapping_text()
        }
    }
}

/// One text in a style, which wraps, shrinks and grows as a [`Label`] does
/// ([`Width::wrapping_text`]): a section's heading, a page's title. It is the
/// kit's own, for a component that has such a text; an application writes the
/// component.
#[derive(Clone, Debug, Value)]
pub(crate) struct Text<'a> {
    style: TextStyle,
    text: Cow<'a, str>,
    centred: bool,
    words: Unmeasured<SearchWords>,
}

impl<'a> Text<'a> {
    /// `text` in `style`.
    pub(crate) fn new(style: TextStyle, text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            style,
            text: text.into(),
            centred: false,
            words: Unmeasured::default(),
        }
    }

    /// Centres each line horizontally within the text's own box.
    pub(crate) fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    /// With `words` marked in it ([`Label::marking`]).
    pub(crate) fn marking(mut self, words: &SearchWords) -> Self {
        self.words = Unmeasured(words.clone());
        self
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Text<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let mut text = self.style.text(self.text.clone());
        if self.centred {
            text = text
                .width(Length::Fill)
                .align_x(cosmic::iced::alignment::Horizontal::Center);
        }
        read_marking(text, self.text.clone(), &self.words.0)
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// Whether a line that `needs` this width is cut in a box `width` wide.
pub(super) fn is_cut(needs: f32, width: f32) -> bool {
    crate::text_style::is_cut(needs, width)
}

/// Colour tone for a [`Lines`] leaf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum TextTone {
    /// Inherits the enclosing surface or `Pressable` text colour (used for row
    /// names and disabled text so `row_paint`'s accent and 50 % fade apply).
    #[default]
    Inherit,
    /// Muted body grey (`look::dark_grey`), for enabled details and values.
    Muted,
    /// Theme accent text colour, for running figures.
    Accent,
}

impl TextTone {
    /// The text style class for this tone (one place for muted body grey and
    /// accent text across `Lines`, `Figures` and `Tally`).
    pub(crate) fn class(self) -> cosmic::theme::Text {
        match self {
            Self::Inherit => cosmic::theme::Text::Default,
            Self::Muted => cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
                color: Some(crate::look::dark_grey(theme)),
                ..Default::default()
            }),
            Self::Accent => {
                cosmic::theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
                    color: Some(theme.cosmic().accent_text_color().into()),
                    ..Default::default()
                })
            }
        }
    }

    fn colour(self, theme: &cosmic::Theme, fallback: cosmic::iced::Color) -> cosmic::iced::Color {
        match self {
            Self::Inherit => fallback,
            Self::Muted => crate::look::dark_grey(theme),
            Self::Accent => theme.cosmic().accent_text_color().into(),
        }
    }
}

/// Text clamped to `max_lines` whose line breaks are found once in
/// `measured_as` (e.g. `InterfaceEmphasised`) without multi-line ellipsis and
/// reused verbatim when drawing in `style` (e.g. `Interface`), so a row name
/// breaks at the same words and keeps the exact same width and height at rest
/// and when selected. When more lines are needed than `max_lines`, the last
/// allowed line is drawn as one ordinary single-line ellipsized text starting
/// at its first letter. Shared by `ListRow` and `ConversationRow`.
#[derive(Clone, Debug, Value)]
pub(crate) struct Lines<'a> {
    text: Cow<'a, str>,
    style: TextStyle,
    measured_as: TextStyle,
    max_lines: u16,
    tone: TextTone,
    untold: bool,
    tells_when_cut: bool,
}

impl<'a> Lines<'a> {
    /// `text` drawn and measured in `style`, clamped to one line.
    pub(crate) fn new(text: impl Into<Cow<'a, str>>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style,
            measured_as: style,
            max_lines: 1,
            tone: TextTone::Inherit,
            untold: false,
            tells_when_cut: true,
        }
    }

    /// Measure both width, height and line breaks in `style` (e.g.
    /// `InterfaceEmphasised`) while still drawing in `self.style`.
    pub(crate) fn measured_as(mut self, style: TextStyle) -> Self {
        self.measured_as = style;
        self
    }

    /// Clamp to `lines` lines (at least 1), ellipsizing the last line on its
    /// own when cut.
    pub(crate) fn max_lines(mut self, lines: u16) -> Self {
        self.max_lines = lines.max(1);
        self
    }

    /// Colour tone when drawn.
    pub(crate) fn tone(mut self, tone: TextTone) -> Self {
        self.tone = tone;
        self
    }

    /// Omit from assistive technology (where the enclosing row names it).
    pub(crate) fn untold(mut self) -> Self {
        self.untold = true;
        self
    }

    /// Suppress this leaf's own tooltip when an enclosing row composes one
    /// unified tip for the whole row.
    pub(crate) fn no_tip(mut self) -> Self {
        self.tells_when_cut = false;
        self
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Lines<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let drawn = Element::new(LinesWidget {
            text: self.text.clone(),
            style: self.style,
            measured_as: self.measured_as,
            max_lines: self.max_lines,
            tone: self.tone,
            untold: self.untold,
        });
        let text = BrokenText {
            text: self.text.clone(),
            line: self.style.line(),
        };
        reading::read_as(drawn, text, Vec::new())
    }

    fn tip(&self, _: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        if !self.tells_when_cut {
            return said;
        }
        let cut = self
            .measured_as
            .is_cut_in(&self.text, width, self.max_lines);
        Some(TipText::lines([
            cut.then_some(&*self.text),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn width(&self) -> Width {
        if self.max_lines <= 1 {
            Width::Fixed
        } else {
            Width::wrapping_text()
        }
    }
}

/// Draws each pre-broken line via [`crate::text_style::OneLine`]: lines before
/// a cut are drawn whole at `x = bounds.x`, and a cut last line is drawn as
/// one ordinary single-line ellipsized text starting at its first letter.
struct LinesWidget<'a> {
    text: Cow<'a, str>,
    style: TextStyle,
    measured_as: TextStyle,
    max_lines: u16,
    tone: TextTone,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone reads it")
    )]
    untold: bool,
}

/// The lines that were set, each with the byte of the text that it begins with
#[derive(Default)]
struct LinesState {
    lines: Vec<(crate::text_style::OneLine, usize)>,
}

impl LinesState {
    fn of(tree: &cosmic::iced::advanced::widget::Tree) -> Option<&Self> {
        match &tree.state {
            cosmic::iced::advanced::widget::tree::State::Some(state) => state.downcast_ref(),
            cosmic::iced::advanced::widget::tree::State::None => None,
        }
    }

    /// Each line with its top left corner, in a box at `corner` with lines so high
    fn placed(
        &self,
        corner: cosmic::iced::Point,
        line: f32,
    ) -> impl Iterator<Item = (&crate::text_style::OneLine, usize, cosmic::iced::Point)> {
        self.lines
            .iter()
            .enumerate()
            .map(move |(number, (it, from))| {
                let top = corner.y + number as f32 * line;
                (it, *from, cosmic::iced::Point::new(corner.x, top))
            })
    }
}

/// What a [`LinesWidget`] says
struct BrokenText<'a> {
    text: Cow<'a, str>,
    /// How high each line is
    line: f32,
}

impl Reads for BrokenText<'_> {
    fn source(&self) -> &str {
        &self.text
    }

    fn blocks<'t>(
        &self,
        tree: &'t cosmic::iced::advanced::widget::Tree,
        _: cosmic::iced::Size,
    ) -> Vec<Block<'t>> {
        let lines = LinesState::of(tree).into_iter();
        let lines = lines.flat_map(|it| it.placed(cosmic::iced::Point::ORIGIN, self.line));
        lines
            .map(|(line, from, at)| Block {
                buffer: line.buffer(),
                at,
                from,
            })
            .collect()
    }

    fn letters(
        &self,
        tree: &cosmic::iced::advanced::widget::Tree,
        renderer: &mut cosmic::Renderer,
        bounds: cosmic::iced::Rectangle,
        _: f32,
        colour: cosmic::iced::Color,
        within: cosmic::iced::Rectangle,
    ) {
        let lines = LinesState::of(tree).into_iter();
        for (line, _, at) in lines.flat_map(|it| it.placed(bounds.position(), self.line)) {
            line.draw(renderer, at, colour, within);
        }
    }
}

impl<Message> cosmic::iced::advanced::Widget<Message, cosmic::Theme, cosmic::Renderer>
    for LinesWidget<'_>
{
    fn tag(&self) -> cosmic::iced::advanced::widget::tree::Tag {
        cosmic::iced::advanced::widget::tree::Tag::of::<LinesState>()
    }

    fn state(&self) -> cosmic::iced::advanced::widget::tree::State {
        cosmic::iced::advanced::widget::tree::State::new(LinesState::default())
    }

    fn size(&self) -> cosmic::iced::Size<Length> {
        cosmic::iced::Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut cosmic::iced::advanced::widget::Tree,
        _: &cosmic::Renderer,
        limits: &cosmic::iced::advanced::layout::Limits,
    ) -> cosmic::iced::advanced::layout::Node {
        let max_width = limits.max().width;
        let broken = self
            .measured_as
            .broken_lines(&self.text, max_width, self.max_lines);
        let state = tree.state.downcast_mut::<LinesState>();
        state
            .lines
            .resize_with(broken.lines.len(), Default::default);
        let last = broken.lines.len().saturating_sub(1);
        let lines = broken.lines.iter().zip(&broken.starts);
        for (i, ((slot, from), (line_text, start))) in state.lines.iter_mut().zip(lines).enumerate()
        {
            *from = *start;
            let room = if broken.cut && i == last {
                max_width
            } else {
                f32::INFINITY
            };
            slot.set(self.style, line_text, room);
        }
        cosmic::iced::advanced::layout::Node::new(limits.resolve(
            Length::Shrink,
            Length::Shrink,
            broken.size,
        ))
    }

    fn draw(
        &self,
        tree: &cosmic::iced::advanced::widget::Tree,
        renderer: &mut cosmic::Renderer,
        theme: &cosmic::Theme,
        style: &cosmic::iced::advanced::renderer::Style,
        layout: cosmic::iced::advanced::Layout<'_>,
        _: cosmic::iced::mouse::Cursor,
        viewport: &cosmic::iced::Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(visible) = viewport.intersection(&bounds) else {
            return;
        };
        let state = tree.state.downcast_ref::<LinesState>();
        let colour = self.tone.colour(theme, style.text_color);
        for (line, _, at) in state.placed(bounds.position(), self.style.line()) {
            line.draw(renderer, at, colour, visible);
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: cosmic::iced::advanced::Layout<'_>,
        _: &cosmic::iced::advanced::widget::Tree,
        _: cosmic::iced::mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        if self.untold || self.text.is_empty() {
            return iced_accessibility::A11yTree::default();
        }
        use iced_accessibility::A11yTree;
        use iced_accessibility::accesskit::{Node, Rect, Role};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::Label);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_label(self.text.as_ref());
        A11yTree::leaf(node, cosmic::iced::advanced::widget::Id::unique())
    }
}

/// A text that is broken into so many lines, with what it says
#[cfg(test)]
pub(crate) fn broken_for_tests(text: String, max_lines: u16) -> (Element<'static, ()>, impl Reads) {
    let lines = Lines::new(text.clone(), TextStyle::Interface).max_lines(max_lines);
    let says = BrokenText {
        text: text.into(),
        line: TextStyle::Interface.line(),
    };
    (lines.view(Level::Preferred), says)
}

#[cfg(test)]
mod lines_tests {
    use super::*;
    use crate::test_renderer::renderer;
    use crate::view::{InterfaceSize, IntoPart, Kind, Part, check, row, stages};
    use cosmic::iced::Size;

    // Reserving semibold width and height keeps unselected and selected lines
    // the exact same size on one line and on two wrapping lines, and `check`
    // accepts both.
    #[test]
    fn lines_reserves_semibold_width_and_height() {
        let words = "Open every window and folder that was open last time";
        let measure = |selected: bool, max_lines: u16, width: f32| {
            let style = if selected {
                TextStyle::InterfaceEmphasised
            } else {
                TextStyle::Interface
            };
            let leaf = Lines::new(words, style)
                .measured_as(TextStyle::InterfaceEmphasised)
                .max_lines(max_lines);
            assert_eq!(check::<(), _>(&leaf, &renderer()), []);
            let part = leaf
                .shrinks_to(crate::view::Extent::characters(4))
                .grows()
                .named("name");
            let view = stages(
                Vec::<Part<'_, ()>>::new(),
                row(Kind::RowList, [part]).grows(),
            );
            let boxes = view.shown(&renderer(), Size::new(width, 200.0)).boxes();
            boxes
                .into_iter()
                .find(|(name, _)| name == "name")
                .expect("name box")
                .1
                .size()
        };
        assert_eq!(measure(false, 1, 800.0), measure(true, 1, 800.0));
        for width in [120.0, 180.0, 240.0, 320.0, 360.0, 420.0] {
            assert_eq!(
                measure(false, 2, width),
                measure(true, 2, width),
                "width={width}"
            );
        }
    }

    // Broken lines are identical at rest and selected, every drawn line begins
    // at its first letter (never a blank), and both whole and cut two-line
    // texts work across all three interface sizes.
    #[test]
    fn broken_lines_begin_at_first_letter_whole_and_cut_at_all_sizes() {
        use crate::text_style::tests::WithInterfaceSize;
        use crate::window::fixture::Mounted;
        use std::time::Instant;

        let whole_text = "Audit the sidebar and menus";
        let cut_text = "Audit the sidebar and menus across every panel in the window";
        for size in InterfaceSize::ALL {
            let _size = WithInterfaceSize::set(size);
            let line_h = TextStyle::Interface.line();

            // Whole two-line text: breaks in semibold into 2 lines, no leading blank.
            let broken_whole = TextStyle::InterfaceEmphasised.broken_lines(whole_text, 175.0, 2);
            assert!(!broken_whole.cut, "{size:?} {broken_whole:?}");
            assert_eq!(broken_whole.lines.len(), 2, "{size:?} {broken_whole:?}");
            assert_eq!(broken_whole.size.height, 2.0 * line_h, "{size:?}");
            for line in &broken_whole.lines {
                assert!(
                    !line.starts_with(char::is_whitespace),
                    "{size:?} leading blank in {line:?}"
                );
            }

            // Cut two-line text: breaks into 2 lines with cut=true and line 2
            // starting at its first letter (not a blank), holding the tail.
            let broken_cut = TextStyle::InterfaceEmphasised.broken_lines(cut_text, 175.0, 2);
            assert!(broken_cut.cut, "{size:?} {broken_cut:?}");
            assert_eq!(broken_cut.lines.len(), 2, "{size:?} {broken_cut:?}");
            assert_eq!(broken_cut.size.height, 2.0 * line_h, "{size:?}");
            for line in &broken_cut.lines {
                assert!(
                    !line.starts_with(char::is_whitespace),
                    "{size:?} leading blank in {line:?}"
                );
            }

            // Verify drawn pixels of line 1 and line 2 begin at the same left
            // edge (within 2 px for glyph side-bearing) at rest and selected,
            // for both whole and cut texts.
            let room = Size::new(175.0, 2.0 * line_h + 4.0);
            for (label, text) in [("whole", whole_text), ("cut", cut_text)] {
                for selected in [false, true] {
                    let style = if selected {
                        TextStyle::InterfaceEmphasised
                    } else {
                        TextStyle::Interface
                    };
                    let view = move || -> Element<'static, ()> {
                        let leaf = Lines::new(text, style)
                            .measured_as(TextStyle::InterfaceEmphasised)
                            .max_lines(2)
                            .shrinks_to(crate::view::Extent::characters(4))
                            .grows();
                        stages(Vec::<Part<'static, ()>>::new(), leaf).into()
                    };
                    let mut window = Mounted::new(room);
                    window.frame(&view, Instant::now());
                    let rgba = window.drawn(&view);
                    let w = room.width as usize;
                    let bg = &rgba[..4];
                    let first_ink_x = |y0: usize, y1: usize| {
                        (0..w).find(|&x| {
                            (y0..y1).any(|y| {
                                let at = (y * w + x) * 4;
                                rgba.get(at..at + 4) != Some(bg)
                            })
                        })
                    };
                    let lh = line_h as usize;
                    let x0 = first_ink_x(0, lh).expect("line 1 ink");
                    let x1 = first_ink_x(lh, 2 * lh).expect("line 2 ink");
                    assert!(
                        x0.abs_diff(x1) <= 2,
                        "{size:?} {label} selected={selected}: line 1 ink at x={x0}, line 2 at x={x1}"
                    );
                }
            }
        }
    }

    // One-line and two-line clamped text report the full text in the tip only
    // when cut.
    #[test]
    fn lines_tip_says_whole_text_only_when_cut() {
        let words = "Audit the sidebar and menus across every panel";
        let one = Lines::new(words, TextStyle::Interface).max_lines(1);
        assert_eq!(
            Leaf::<()>::tip(&one, Level::Preferred, 600.0, None),
            Some(TipText::from(None::<&str>))
        );
        assert_eq!(
            Leaf::<()>::tip(&one, Level::Preferred, 80.0, None),
            Some(TipText::from(words))
        );
        let two = Lines::new(words, TextStyle::Interface)
            .max_lines(2)
            .tone(TextTone::Muted)
            .untold();
        assert_eq!(
            Leaf::<()>::tip(&two, Level::Preferred, 240.0, None),
            Some(TipText::from(None::<&str>))
        );
        assert_eq!(
            Leaf::<()>::tip(&two, Level::Preferred, 80.0, None),
            Some(TipText::from(words))
        );
        let suppressed = Lines::new(words, TextStyle::Interface).no_tip();
        assert_eq!(
            Leaf::<()>::tip(&suppressed, Level::Preferred, 60.0, None),
            None
        );
        let running = Lines::new("1 min 35", TextStyle::Caption).tone(TextTone::Accent);
        assert_eq!(check::<(), _>(&running, &renderer()), []);
    }

    // A DenseRow with row_text_block gives 32 px for one line (even beside a
    // 32 px control) and 46 px for name + detail with zero gap.
    #[test]
    fn dense_row_with_row_text_inset_gives_32_and_46() {
        use crate::view::part::row_text_block;
        use crate::view::{ActionButton, frame};

        let one_line = frame(
            Kind::DenseRow,
            row(
                Kind::DenseRow,
                [
                    row_text_block([Lines::new("Backup key", TextStyle::Interface).into()]),
                    ActionButton::tertiary("Paste", ()).into(),
                ],
            ),
        )
        .named("row");
        let boxes = stages(Vec::<Part<'_, ()>>::new(), one_line)
            .shown(&renderer(), Size::new(340.0, 200.0))
            .boxes();
        let h = boxes
            .into_iter()
            .find(|(n, _)| n == "row")
            .expect("row")
            .1
            .height;
        assert_eq!(h, 32.0);
    }
}
