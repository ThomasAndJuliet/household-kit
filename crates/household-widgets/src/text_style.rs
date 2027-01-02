// SPDX-License-Identifier: GPL-3.0-only

//! The type scale: the size, the line and the font of a text of the
//! interface, and the one setting they follow.
//!
//! The rule is that a text of the interface is made from a style. The kit
//! does not keep the rule everywhere yet: "Where the rule is not kept yet",
//! at the end, is the list, and it is the whole of it.
//!
//! # A text has a style, and the style says everything
//!
//! A text of the interface is in one of seven styles ([`TextStyle`]). The
//! names are the design library's (Foundations, Typography), and each style
//! is for what the library says it is for: `Interface` for menus, fields,
//! dropdowns, rows and tooltips; `Caption` for a setting's description; and
//! so on down the list at [`TextStyle`]. A style answers three questions
//! together: the size of the text, the height of its line, and its font.
//! It also says how the text is shaped, which is the same for every style
//! ("Shaping", below). A text made from its style needs nothing else:
//!
//! ```
//! use household_widgets::view::TextStyle;
//!
//! fn saved<'a>() -> cosmic::widget::Text<'a, cosmic::Theme, cosmic::Renderer> {
//!     TextStyle::Caption.text("Saved a minute ago")
//! }
//! ```
//!
//! What comes back is the toolkit's own text, so whether it wraps, or is
//! cut and ends in an ellipsis, is said on it as on any text. Its size, its
//! line and its font are not said again: they are the style's.
//!
//! # The scale
//!
//! There is one number, the interface size ([`InterfaceSize`]), and each
//! style is that number and a difference of its own:
//!
//! | Style | Size | Weight |
//! |---|---|---|
//! | Page title | interface + 6 | semibold |
//! | Section heading | interface + 2 | semibold |
//! | Interface | interface | regular |
//! | Interface emphasised | interface | semibold |
//! | Caption | interface − 2 | regular |
//! | Caption emphasised | interface − 2 | semibold |
//! | Monospace | interface | regular, in the monospace font |
//!
//! A line is as high as the smaller of one and a half times the size, and
//! the size and 6. That gives, size over line, in whole pixels:
//!
//! | Interface size | Caption | Interface, Monospace | Section heading | Page title |
//! |---|---|---|---|---|
//! | 14 | 12/18 | 14/20 | 16/22 | 20/26 |
//! | 16 | 14/20 | 16/22 | 18/24 | 22/28 |
//! | 18 | 16/22 | 18/24 | 20/26 | 24/30 |
//!
//! **Whose each rule is.** The row at 14, the rule for the line and the two
//! weights (regular and semibold, and no other) are the design's
//! (27 November 2026). The design draws the scale at 14 and says that it
//! follows one setting; it gives no rule for the other sizes. That each
//! style keeps its difference from the interface size, that the setting has
//! these three sizes, and that a monospace text of the interface follows
//! the setting, are the kit's choices. The three are the sizes from the
//! design's 14 up at which every size and line is an even whole pixel,
//! which the design asks of the scale; at 12 the caption would be 10 on a
//! line of 15, so 12 is not offered.
//!
//! **The fonts** are the desktop's: the interface font and the monospace
//! font of the toolkit's configuration, read each time a text is made,
//! because the desktop's settings change them while an application runs.
//! The font of a terminal or of the code in a document is that
//! application's own choice and is not read here.
//!
//! **Shaping.** A text of a style is shaped in full
//! ([`TextStyle::shaping`]): with kerning, with ligatures, and with another
//! font for a glyph its own lacks. The toolkit's default is not that in
//! every build. It is a feature of the build (`advanced-shaping`), and
//! without the feature a text that is all ASCII is set glyph by glyph,
//! which is a little wider or narrower. Left to the default, a text would
//! be as wide as the build made it, and a width measured here
//! ([`TextStyle::width_of`]) would differ from the width of a text the
//! toolkit always shapes in full, as it does a text in several spans (a
//! menu's underlined "Show more"). So the style says it, a text and its
//! measurement are shaped alike in every build, and a component that draws
//! its text itself asks the style.
//!
//! # The interface size is ambient
//!
//! The setting is a value of the kit's, one for a thread
//! ([`set_interface_size`], [`interface_size`]), and a style reads it at
//! the moment a text is made or measured. Nothing hands it down, for there
//! is nowhere for it to travel: the toolkit fixes its own default text size
//! when the renderer is made and has no way to change it afterwards; the
//! theme and the toolkit's configuration carry no size; and a component's
//! drawing is given its form and nothing else, so a size handed down would
//! be an argument of every text in every application. The toolkit's fonts
//! are ambient too, but one for the process where this is one for a thread.
//!
//! **Set it before a view is built, never during.** An application sets it
//! where it applies its settings: at start, and in `update` when the
//! setting changes. A text keeps the size it was made with, so a change
//! part of the way through building a view would leave that view in two
//! sizes. After `update` the toolkit builds the view again, and a text made
//! from a style is made afresh at the new size.
//!
//! **One for a thread.** The interface is built and laid out on one thread,
//! and there it is one value for every window. It is kept for the thread,
//! and not for the process, so that tests running side by side can each set
//! it. The cost is that a text made or measured on another thread is at the
//! default size, whatever the interface's thread was given.
//!
//! # Nothing measured outlasts a change
//!
//! A size that was measured and kept is right only while the text it was
//! measured from would be made the same again. Everything a style reads is
//! therefore one number, [`in_force`], and the rule is that whatever keeps
//! a measurement of text must keep it under that number. These do:
//!
//! - a component's kept sizes (`layout_answers.rs`, "surroundings");
//! - the content boxes' shaped texts and formulas, and the widths of the
//!   few pieces they set themselves (`content.rs`, `shaping_key`, which
//!   each of the three stores asks);
//! - the heights a scrolling list has learned of its items
//!   (`scroll_list_geometry.rs`);
//! - the widths this module keeps itself ([`TextStyle::width_of`]), the
//!   width of one character among them, which a length in text units is
//!   counted in (`view_measure.rs`);
//! - the state of a short text box (`short_text_box.rs`, `set_in`), which
//!   holds paragraphs the toolkit has shaped, and with them the number they
//!   were shaped under;
//! - a line of text that a widget draws itself ([`OneLine`]).
//!
//! The toolkit's own default text size is not the interface size. It is
//! fixed when the renderer is made, and it is what a text that names no
//! size is drawn at. A component's kept sizes are under it as well, because
//! such texts exist (the list below).
//!
//! # An icon beside a text follows the text
//!
//! A plain icon is tied to the size of the text it stands beside (23 November
//! 2026), and has no size of its own. There are two relations, and each is a
//! function of the text's style:
//!
//! - **letter-sized** ([`TextStyle::letter_sized`]), the size and 2, "so
//!   that the icon's keyline is as tall as the text": an action's icon, a
//!   menu row's icon and its mark, a caret, a tab's icon, a choice's icon;
//! - **line-sized** ([`TextStyle::line_sized`]), the text's line, "for
//!   information icons and where a group must match".
//!
//! Every size and line of the scale is an even whole pixel, so both are
//! sizes an icon has a fitted drawing at. Whatever the kit draws as a plain
//! icon beside a text asks one of the two, of that text's style, and a
//! column or a gap that is as wide as an icon asks the same; none is a
//! number of its own. They follow the interface size as the text does, so
//! what is kept under [`in_force`] is right for them as well.
//!
//! An icon whose size is its frame's is not tied to a text: an
//! application's logo, an agent's icon in a block, a picture. The busy
//! mark is tied to its text as a plain icon is: a spinner takes the style
//! it stands beside and is letter-sized unless it is said to be
//! line-sized, and the same mark drawn on a surface of its own is made
//! from the same value (`busy.rs`, `Mark`).
//!
//! # Where the rule is not kept yet
//!
//! This is the one list of the exceptions. A step that moves a component to
//! the styles takes its line out, and the section goes with the last line.
//!
//! **What Clippy refuses, and where it is allowed.** A size, a line
//! height, a font or a shaping written on the toolkit's text
//! (`Text::size`, `::line_height`, `::font`, `::font_maybe`, `::shaping`)
//! is refused in this crate (`clippy.toml`, `disallowed-methods`), and so
//! are the toolkit's presets (`title1` to `title4`, `heading`,
//! `caption_heading`, `body`, `caption` and `monotext` of
//! `cosmic::widget::text`), which write them inside the toolkit. An
//! application copies these entries into its own `clippy.toml`. It is
//! allowed, each time with its reason written at the place, in
//! [`TextStyle::text`], which is the one door, and in three helpers of
//! tests whose text is on purpose no style's: the toolkit's settings row in
//! the toolkit's own type (`layout_decorator_tests.rs`), a text at sizes of
//! the test's own (`layout.rs`, `renderer_minimum_tests`) and the toolkit's
//! text as it is (`view_tests.rs`, `Line`). The content boxes need no
//! allowance: they shape their text themselves and write nothing on the
//! toolkit's text.
//!
//! What the entries do not see, and a reader has to look for:
//!
//! - a plain `widget::text(..)` on which nothing is written: it is drawn at
//!   the renderer's default size ("Texts that name no size", below);
//! - a `text::Text { .. }` value given to a paragraph or to the renderer's
//!   `fill_text`, whose size, line and font are fields and no method's; the
//!   kit makes one only in this module, and a component that draws its text
//!   itself has it from here ([`OneLine`]);
//! - the spans of a rich text;
//! - the size, line and font that a text input, an editor or a dropdown of
//!   the toolkit's is given by its own methods (each is in this list or is
//!   given a style's values where it is built);
//! - the words the toolkit sets itself in its other widgets: its text
//!   buttons, its settings items, an input's helper text.
//!
//! **What follows [`set_interface_size`] today:**
//!
//! - the two texts of a [`Label`](crate::view::Label), and a length in text
//!   units ([`Extent`](crate::view::Extent));
//! - a button's label, the split button's with it, and a switch's label;
//! - a tip that is words alone ([`Tip::text`](crate::tooltip::Tip::text)),
//!   and the text of a hover card (`hover_card::text_box`);
//! - the labels of a segmented control and its tips;
//! - what is typed into a short text box, its placeholder and its label;
//!   and the label of a form's field (`view_field.rs`);
//! - the text of a closed dropdown, and every word of a menu, a dropdown's
//!   open list and the text box's own menu among them (a row's label, its
//!   shortcut, a second line, "Show more", the reason a greyed row gives),
//!   with the widths a menu is measured to, and the titles of a menu bar;
//! - the text of a content box, whose style its caller names
//!   (`content.rs`), the code and maths in it with it;
//! - of the tab strip, what is its own: the line that says what a tab does,
//!   the tips of its overflow buttons, and the least room of a title,
//!   measured in the `Interface` style, which a tab's title is in;
//! - the labels of the section tabs (`tabs.rs`) and the words of their
//!   narrowest form;
//! - the busy spinner, which is sized by the text it stands beside
//!   (`busy.rs`, `Mark`), and the icons all of these draw beside their
//!   text (above);
//! - the heights that are a line and the room round it: a control's and a
//!   toggle's (`spacing.rs`), a row's in a window's menus, and the first
//!   lines of a settings row, which its control is centred on (`level.rs`).
//!
//! What does not follow it, or not wholly, is named below, each with its
//! place. At an interface size that is not 14 one of those no longer
//! matches what follows the setting. An application offers another size
//! than 14 only when it shows none of them.
//!
//! **Sizes derived outside this module.** One: code and maths inside a
//! content box are sized by `household-type` from the size of the box's
//! style (`content.rs`, `content_inline.rs`, `content_formula.rs`), so
//! that they sit with the words round them. The box's line stays the
//! style's.
//!
//! **Texts that name no size**, and so are drawn at the renderer's default
//! size. Where such a text is libcosmic's `text(..)` its font is the
//! toolkit's interface font, which that function names; the toolkit's text
//! input names no font either, and is in the renderer's.
//!
//! - the text box of many lines, which is the toolkit's editor at its own
//!   size unless its caller gives one (`text_box.rs`);
//! - the helper text under a short text box, which the toolkit's input
//!   sets at 10 on 14 (`short_text_box.rs`, `Field::helper_text`).
//!
//! **Weights.** The words a content box's source marks strong (`**so**`)
//! are in the scale's semibold (`content_inline.rs`, `strong`), and code so
//! marked is in the `Monospace` style's own weight (there, `look`); a bold
//! letter in a formula is the maths font's own, and no weight of a text.
//!
//! **Heights that do not follow the line.** A text box's own menu
//! (`text_menu.rs`) is libcosmic's pop-up, whose rows are libcosmic's
//! `menu_button`, 36 high whatever the interface size, with 4 above and
//! below what is in them. Its words follow the setting and its rows do
//! not: a row is not a control high (32, 34, 36), and a second line
//! ([`MenuItem::detail`](crate::menu::MenuItem)) does not fit in it at any
//! size. The kit cannot mend it; it is the toolkit's row.
//!
//! The tabs (`tabs.rs`) are 44 high, or as high as their caller says, at
//! every interface size; the tab strip (`tab_strip.rs`) is a control high.
//!
//! The password box is 32 at every size, where a plain box and a search box
//! are a control high (32, 34, 36), and its sides are the toolkit's 8 with
//! its icon button's own 8 inside, where a plain box's are the scale's
//! `SPACE_XS`, 12 (`short_text_box.rs`). The toolkit's input takes no
//! height, so a box with an icon button in it is as high as that button, and
//! the toolkit sets that button's padding itself. It lasts until the short
//! text box is the kit's own on iced; nothing is to be changed in the
//! toolkit for it.
//!
//! **Icons that are the toolkit's.** The icons of the toolkit's own
//! widgets are the size the toolkit draws them, 16 at every interface
//! size: the clear button of a search box and the eye of a password box
//! (`short_text_box.rs`), which the toolkit's input makes
//! and pads itself. A box's own leading or trailing element
//! (`Field::leading_icon`, `Field::trailing_icon`) is its caller's.
//!
//! **A line that is the toolkit's.** The underline of an underlined text that
//! may wrap ([`TextStyle::underlined`]) is drawn by the toolkit's text in
//! spans, where the toolkit puts it and as thick as it draws it: below the
//! baseline by a part of the size that is not a whole pixel, so it may
//! fall between two rows of pixels. The label of a Tertiary button is one line
//! and draws its own (`button.rs`), in the same place.
//!
//! **The test fonts** are put in place where this module is asked for a
//! font ([`interface_font`], [`monospace_font`]), and also, for itself,
//! by the content boxes' shaping (`content.rs`), which does not ask this
//! module before it measures.

use cosmic::iced::advanced::graphics::text::{cosmic_text, font_system, to_attributes};
use cosmic::iced::advanced::text::{self, LineHeight, Paragraph as _};
use cosmic::iced::font::Weight;
use cosmic::iced::widget::text::IntoFragment;
use cosmic::iced::{Font, Pixels, Size};
use cosmic::widget;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// How much wider than its room a line must be to count as cut: less is
/// the arithmetic of the layout, and the text widget draws the line whole.
const CUT_BY: f32 = 0.01;

/// Whether a line that `needs` this width is cut in a box `width` wide.
pub(crate) fn is_cut(needs: f32, width: f32) -> bool {
    needs > width + CUT_BY
}

/// Visual lines produced by breaking a string in a style without ellipsis
/// ([`TextStyle::broken_lines`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BrokenLines<'a> {
    /// Text for each visual line to draw (at most `max_lines`). When `cut` is
    /// true, the last entry holds the remaining text starting at that line's
    /// first non-blank character so it can be drawn as one ordinary
    /// single-line ellipsized text.
    pub(crate) lines: Vec<Cow<'a, str>>,
    /// The byte of the string that each of them begins with.
    pub(crate) starts: Vec<usize>,
    /// Whether the text exceeded `max_lines` (or overflowed a single line).
    pub(crate) cut: bool,
    /// Bounding box in the breaking style (`width` × `lines.len() * line()`).
    pub(crate) size: Size,
}

/// A text style of the design library (Foundations, Typography). The names
/// are the library's, and so is what each is for. The module's
/// documentation has the scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextStyle {
    /// `UI/Page title`: the title of a page inside a window (Settings,
    /// Keyboard shortcuts, About).
    PageTitle,
    /// `UI/Section heading`: a section of the Settings, the title of a
    /// dialog, the header of a card.
    SectionHeading,
    /// `UI/Interface`: the one line of menus, fields, dropdowns, rows and
    /// tooltips.
    Interface,
    /// `UI/Interface emphasised`: buttons, a chosen option, an entry of the
    /// navigation.
    InterfaceEmphasised,
    /// `UI/Caption`: a setting's description, a menu's detail line, a
    /// timestamp, a field's help and its error.
    Caption,
    /// `UI/Caption emphasised`: a compact subheading, the label of a piece
    /// of metadata.
    CaptionEmphasised,
    /// `Monospace/Terminal and code`, where it stands in the interface: a
    /// command, a path.
    Monospace,
}

/// How a text of a style wraps: between words, and inside a word that is
/// wider than a line by itself.
const WRAPPING: text::Wrapping = text::Wrapping::WordOrGlyph;

impl TextStyle {
    /// The size of the text in logical pixels, a whole number, at the
    /// interface size in force.
    pub fn size(self) -> f32 {
        let interface = f32::from(interface_size().pixels());
        match self {
            Self::PageTitle => interface + 6.0,
            Self::SectionHeading => interface + 2.0,
            Self::Interface | Self::InterfaceEmphasised | Self::Monospace => interface,
            Self::Caption | Self::CaptionEmphasised => interface - 2.0,
        }
    }

    /// The height of one line in logical pixels, a whole number: the
    /// smaller of one and a half times the size, and the size and 6.
    pub fn line(self) -> f32 {
        let size = self.size();
        (1.5 * size).min(size + 6.0)
    }

    /// The size of a letter-sized icon beside a text of this style: the
    /// text's size and 2, so that the icon's keyline is as tall as the
    /// text. With Interface it is 16, 18 and 20 at the three sizes.
    pub fn letter_sized(self) -> u16 {
        // A size is a small whole number of pixels
        (self.size() + 2.0) as u16
    }

    /// The size of a line-sized icon beside a text of this style: the
    /// text's line, or the even size just below a line that is not an even
    /// number of pixels. With Interface it is 20, 22 and 24.
    pub fn line_sized(self) -> u16 {
        let line = self.line().floor() as u16;
        line - line % 2
    }

    /// The height of one line, as the toolkit's texts take it.
    pub fn line_height(self) -> LineHeight {
        LineHeight::Absolute(Pixels(self.line()))
    }

    /// The font: the desktop's interface font, regular or semibold, or its
    /// monospace font.
    pub fn font(self) -> Font {
        match self {
            Self::Interface | Self::Caption => interface_font(),
            Self::PageTitle
            | Self::SectionHeading
            | Self::InterfaceEmphasised
            | Self::CaptionEmphasised => Font {
                weight: Weight::Semibold,
                ..interface_font()
            },
            Self::Monospace => monospace_font(),
        }
    }

    /// How the text is shaped: in full, for every style and in every build
    /// (the module's documentation, "Shaping"). It is asked by a component
    /// that hands its text's type to something else piece by piece (an
    /// application's leaf that draws its own text); [`text`](Self::text) and
    /// [`width_of`](Self::width_of) have asked already.
    pub fn shaping(self) -> text::Shaping {
        text::Shaping::Advanced
    }

    /// A text in this style. Where it has less room than its words it wraps
    /// between words, and a word that does not fit a line alone is broken
    /// inside ([`WRAPPING`]): the kit's rule for every text that wraps, so
    /// that no text is wider than its box. It is the toolkit's own text, so
    /// a caller whose text is one line says `Wrapping::None` and an ellipsis
    /// on it as ever.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one door: here a style is written onto a text"
    )]
    pub fn text<'a>(
        self,
        content: impl IntoFragment<'a>,
    ) -> widget::Text<'a, cosmic::Theme, cosmic::Renderer> {
        widget::Text::new(content)
            .size(self.size())
            .line_height(self.line_height())
            .font(self.font())
            .shaping(self.shaping())
            .wrapping(WRAPPING)
    }

    /// A text in this style, underlined, which wraps as any other: a menu's
    /// "Show more". A text in spans is never cut with an ellipsis, so the label
    /// of a button is not made here. The toolkit can say an
    /// underline of a span of a text and not of a text, so this is a text
    /// of one span with the style's size, line and font; a text in spans is
    /// always shaped in full, as the style's is. It has no links: `()` is
    /// the type of the link it never has.
    pub(crate) fn underlined<'a, M>(
        self,
        content: String,
    ) -> cosmic::iced::widget::text::Rich<'a, (), M, cosmic::Theme, cosmic::Renderer> {
        let span: cosmic::iced::widget::text::Span<'a, (), Font> =
            cosmic::iced::widget::text::Span::new(content)
                .underline(true)
                .font(self.font());
        cosmic::iced::widget::rich_text([span])
            .size(self.size())
            .line_height(self.line_height())
            .wrapping(WRAPPING)
    }

    /// `content` in this style as the toolkit's own value of a text to
    /// shape or to draw: the style's size, line, font and shaping, on one
    /// line with all the room it wants, at the left and the top. It is
    /// what [`width_of`](Self::width_of) measures, and what a component
    /// that draws its text itself keeps from the moment it is made, so that
    /// what it draws is what was measured; such a component changes the
    /// bounds, the alignment, the wrapping and the ellipsis, which are
    /// where the text goes and not its type.
    pub(crate) fn plain<Content>(self, content: Content) -> text::Text<Content, Font> {
        text::Text {
            content,
            bounds: Size::INFINITE,
            size: Pixels(self.size()),
            line_height: self.line_height(),
            font: self.font(),
            align_x: text::Alignment::Default,
            align_y: cosmic::iced::alignment::Vertical::Top,
            shaping: self.shaping(),
            wrapping: text::Wrapping::None,
            ellipsize: text::Ellipsize::default(),
        }
    }

    /// The width of `text` on one line in this style: what
    /// [`text`](Self::text) is laid out as wide as, where it is not
    /// wrapped.
    ///
    /// A width is kept once measured, for the thread, and no longer than
    /// what it was measured under is in force ([`in_force`]).
    pub(crate) fn width_of(self, text: &str) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let under = in_force();
        let kept = WIDTHS.try_with(|widths| {
            let mut widths = widths.try_borrow_mut().ok()?;
            if widths.under != under {
                widths.under = under;
                widths.of.clear();
            }
            widths.of.get(&(self, text.to_owned())).copied()
        });
        if let Ok(Some(width)) = kept {
            return width;
        }
        #[cfg(test)]
        WIDTHS_MEASURED.set(WIDTHS_MEASURED.get() + 1);
        let paragraph =
            <cosmic::Renderer as text::Renderer>::Paragraph::with_text(self.plain(text));
        let width = paragraph.min_bounds().width;
        let _ = WIDTHS.try_with(|widths| {
            if let Ok(mut widths) = widths.try_borrow_mut() {
                if widths.of.len() >= WIDTHS_KEPT {
                    widths.of.clear();
                }
                widths.of.insert((self, text.to_owned()), width);
            }
        });
        width
    }

    /// Breaks `text` into at most `max_lines` visual lines in this style at
    /// `width` without ellipsis. When the text exceeds `max_lines`, `cut` is
    /// true and the last returned line is the remaining text starting at that
    /// line's first non-blank character, ready for an ordinary single-line
    /// ellipsis (`OneLine`).
    pub(crate) fn broken_lines<'a>(
        self,
        text: &'a str,
        width: f32,
        max_lines: u16,
    ) -> BrokenLines<'a> {
        let limit = usize::from(max_lines.max(1));
        let line_h = self.line();
        if text.is_empty() {
            return BrokenLines {
                lines: vec![Cow::Borrowed("")],
                starts: vec![0],
                cut: false,
                size: Size::new(0.0, line_h),
            };
        }
        if limit == 1 {
            let full = self.width_of(text);
            let cut = width.is_finite() && is_cut(full, width);
            let used = if width.is_finite() {
                full.min(width.max(0.0))
            } else {
                full
            };
            return BrokenLines {
                lines: vec![Cow::Borrowed(text)],
                starts: vec![0],
                cut,
                size: Size::new(used, line_h),
            };
        }

        // Paragraph byte offsets in `text` (cosmic-text splits on '\n').
        let mut para_starts = vec![0_usize];
        for (at, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                para_starts.push(at + 1);
            }
        }

        #[cfg(any(test, feature = "spec"))]
        crate::test_fonts::pin();
        let mut fonts = font_system().write().unwrap_or_else(|p| p.into_inner());
        let mut buffer =
            cosmic_text::Buffer::new_empty(cosmic_text::Metrics::new(self.size(), line_h));
        buffer.set_size(width.is_finite().then(|| width.max(0.0)), None);
        buffer.set_wrap(cosmic_text::Wrap::WordOrGlyph);
        let attrs = to_attributes(self.font());
        buffer.set_rich_text(
            [(text, attrs.clone())],
            &attrs,
            cosmic_text::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(fonts.raw(), false);

        let mut runs: Vec<(usize, usize, f32)> = Vec::new();
        for run in buffer.layout_runs() {
            let base = para_starts.get(run.line_i).copied().unwrap_or(0);
            if let (Some(start), Some(end)) = (
                run.glyphs.iter().map(|g| g.start).min(),
                run.glyphs.iter().map(|g| g.end).max(),
            ) {
                runs.push((base + start, base + end, run.line_w));
            } else {
                runs.push((base, base, 0.0));
            }
        }
        drop(fonts);

        if runs.is_empty() {
            return BrokenLines {
                lines: vec![Cow::Borrowed(text)],
                starts: vec![0],
                cut: false,
                size: Size::new(0.0, line_h),
            };
        }

        let cut = runs.len() > limit;
        let shown = runs.len().min(limit);
        let mut lines = Vec::with_capacity(shown);
        let mut starts = Vec::with_capacity(shown);
        let mut widest: f32 = 0.0;
        for (i, &(start, end, run_w)) in runs.iter().take(shown).enumerate() {
            if cut && i + 1 == shown {
                let tail = text.get(start..).unwrap_or("").trim_start();
                starts.push(text.len() - tail.len());
                // One byte for one, so that each letter stays at its own place
                const BREAKS: [char; 2] = ['\r', '\n'];
                let tail = if tail.contains(BREAKS) {
                    Cow::Owned(tail.replace(BREAKS, " "))
                } else {
                    Cow::Borrowed(tail)
                };
                lines.push(tail);
                widest = if width.is_finite() {
                    width.max(0.0)
                } else {
                    widest.max(run_w)
                };
            } else {
                let raw = text.get(start..end).unwrap_or("");
                let whole = raw.trim_end_matches(|c: char| c.is_whitespace());
                let trimmed = if i > 0 {
                    whole.trim_start_matches(' ')
                } else {
                    whole
                };
                starts.push(start + whole.len() - trimmed.len());
                lines.push(Cow::Borrowed(trimmed));
                widest = widest.max(run_w);
            }
        }
        if width.is_finite() {
            widest = widest.min(width.max(0.0));
        }
        BrokenLines {
            lines,
            starts,
            cut,
            size: Size::new(widest, shown as f32 * line_h),
        }
    }

    /// Whether `text` set in this style is cut when clamped to `max_lines` in
    /// a box `width` wide.
    pub(crate) fn is_cut_in(self, text: &str, width: f32, max_lines: u16) -> bool {
        self.broken_lines(text, width, max_lines).cut
    }
}

/// The widths [`TextStyle::width_of`] has measured, and what they were
/// measured under.
#[derive(Default)]
struct Widths {
    /// [`in_force`] when they were measured.
    under: u64,
    of: HashMap<(TextStyle, String), f32>,
}

/// How many widths a thread keeps before it starts again.
const WIDTHS_KEPT: usize = 4096;

thread_local! {
    static WIDTHS: RefCell<Widths> = RefCell::new(Widths::default());
}

#[cfg(test)]
thread_local! {
    /// How many widths were measured, and not found kept, on this thread.
    pub(crate) static WIDTHS_MEASURED: Cell<usize> = const { Cell::new(0) };
}

/// The interface size: the one text size setting of an application, which
/// each style follows (the module's documentation, "The scale"). It has
/// three sizes and no other, so a size at which the scale is not in even
/// whole pixels can be neither offered nor set: 12 is not one, since its
/// caption would be 10 on a line of 15.
///
/// A Settings page offers [`InterfaceSize::ALL`]. What a stored number that
/// is none of the three becomes is the application's to say, where it reads
/// its settings: [`InterfaceSize::from_pixels`] gives none for it.
///
/// ```
/// use household_widgets::view::InterfaceSize;
///
/// assert_eq!(InterfaceSize::default().pixels(), 14);
/// assert_eq!(InterfaceSize::from_pixels(16), Some(InterfaceSize::Sixteen));
/// assert_eq!(InterfaceSize::from_pixels(15), None);
/// assert_eq!(InterfaceSize::from_pixels(12), None);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InterfaceSize {
    /// 14 px: the size the design is drawn at.
    #[default]
    Fourteen,
    /// 16 px.
    Sixteen,
    /// 18 px.
    Eighteen,
}

impl InterfaceSize {
    /// The three sizes, smallest first.
    pub const ALL: [Self; 3] = [Self::Fourteen, Self::Sixteen, Self::Eighteen];

    /// The size in logical pixels.
    pub const fn pixels(self) -> u8 {
        match self {
            Self::Fourteen => 14,
            Self::Sixteen => 16,
            Self::Eighteen => 18,
        }
    }

    /// The size that is `pixels` logical pixels; none for a number that is
    /// not one of the three.
    pub const fn from_pixels(pixels: u8) -> Option<Self> {
        match pixels {
            14 => Some(Self::Fourteen),
            16 => Some(Self::Sixteen),
            18 => Some(Self::Eighteen),
            _ => None,
        }
    }
}

thread_local! {
    /// The interface size in force on this thread.
    static INTERFACE_SIZE: Cell<InterfaceSize> = const { Cell::new(InterfaceSize::Fourteen) };
}

/// Sets the interface size for this thread: a text made from a style from
/// now on is at it. An application calls it where it applies its settings,
/// at start and when the setting changes, **before a view is built and
/// never while one is being built** (the module's documentation, "The
/// interface size is ambient").
///
/// Not every component of the kit is made from the styles yet, and one
/// that is not stays as it was: the module's documentation, "Where the
/// rule is not kept yet", says which follow this today.
pub fn set_interface_size(size: InterfaceSize) {
    // A thread that is ending has no texts left to make.
    let _ = INTERFACE_SIZE.try_with(|kept| kept.set(size));
}

/// The interface size in force on this thread: for a Settings page, which
/// shows it, and for the key of anything an application builds once and
/// keeps (a view kept by the toolkit's `lazy` holds the texts it was built
/// with, so the size belongs in what it is kept under).
pub fn interface_size() -> InterfaceSize {
    INTERFACE_SIZE.try_with(Cell::get).unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// The interface font for this thread, in place of the toolkit's. The
    /// toolkit's own is one for the process, and the tests run side by
    /// side: a test that changed it would change the widths every other
    /// test measures.
    pub(crate) static INTERFACE_FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
    /// The monospace font for this thread, in place of the toolkit's, for
    /// the same reason.
    pub(crate) static MONOSPACE_FONT: RefCell<Option<Font>> = const { RefCell::new(None) };
}

/// The interface font: what the toolkit's text is set in where a widget
/// names no font. The toolkit reads it from its configuration each time a
/// view is built, and the configuration changes while an app runs (the
/// font chosen in the desktop's settings), so it is not the renderer's
/// default font, which is set once at start.
///
/// In a test the fonts are the test fonts (`test_fonts`), and they are put
/// in place here and in [`monospace_font`], where a font is asked for and
/// before it is answered: a text carries its font's name from the moment
/// it is made, so a text made before the fonts were in place would name a
/// family the test fonts do not have. Everything in this module that makes
/// or measures a text, or says what text is set in, asks one of the two.
pub(crate) fn interface_font() -> Font {
    #[cfg(any(test, feature = "spec"))]
    crate::test_fonts::pin();
    #[cfg(test)]
    if let Some(font) = INTERFACE_FONT.with(|font| *font.borrow()) {
        return font;
    }
    cosmic::font::default()
}

/// One line of text in a style, for a widget that draws its words itself and
/// gives them a room of its own reckoning: the closed dropdown, a part of the
/// segmented control. Words that are wider than their room end in an ellipsis.
///
/// The widget keeps it in its tree. It sets the words as it is laid out, when it
/// knows their room, and draws them from there. They are set once and not at
/// each frame, and set anew when they, their style, their room or what text is
/// set in ([`in_force`]) has changed.
///
/// It is not [`fill_text`](text::Renderer::fill_text), which takes the words at
/// each frame and would be the plainer way for one line. The toolkit keeps what that
/// draws by its words and its room, and has no place in that for the ellipsis:
/// such words are drawn whole, out of their room.
#[derive(Default)]
pub(crate) struct OneLine {
    line: text::paragraph::Plain<<cosmic::Renderer as text::Renderer>::Paragraph>,
    /// What text was set in when this was set
    under: u64,
}

impl OneLine {
    /// Sets `words` in `style` in a room so wide. What is wider by less than a
    /// hundredth of a pixel fits, since a room that was reckoned from the words'
    /// own width comes out so
    pub(crate) fn set(&mut self, style: TextStyle, words: &str, room: f32) {
        let under = in_force();
        if self.under != under {
            *self = Self {
                under,
                ..Self::default()
            };
        }
        let whole = !is_cut(style.width_of(words), room);
        let width = if whole { f32::INFINITY } else { room.max(0.0) };
        self.line.update(text::Text {
            bounds: Size::new(width, f32::INFINITY),
            ellipsize: text::Ellipsize::End(text::EllipsizeHeightLimit::Lines(1)),
            ..style.plain(words)
        });
    }

    /// The line as it was shaped
    pub(crate) fn buffer(&self) -> &cosmic_text::Buffer {
        self.line.raw().buffer()
    }

    /// Draws the words with their line's top left at `at`, a line high, and
    /// nothing of them outside `visible`
    pub(crate) fn draw(
        &self,
        renderer: &mut cosmic::Renderer,
        at: cosmic::iced::Point,
        colour: cosmic::iced::Color,
        visible: cosmic::iced::Rectangle,
    ) {
        use text::Renderer as _;
        renderer.fill_paragraph(self.line.raw(), at, colour, visible);
    }
}

/// The monospace font: what the toolkit sets code and figures in. Like the
/// interface font it is read from the toolkit's configuration, which
/// changes while an app runs. The test fonts are put in place here as in
/// [`interface_font`].
pub(crate) fn monospace_font() -> Font {
    #[cfg(any(test, feature = "spec"))]
    crate::test_fonts::pin();
    #[cfg(test)]
    if let Some(font) = MONOSPACE_FONT.with(|font| *font.borrow()) {
        return font;
    }
    cosmic::font::mono()
}

/// Everything text is set in, as one number: the interface font, the
/// monospace font, the version of the font system, which counts the fonts
/// loaded since start (a font that arrives late changes the shape of text
/// that fell back to another until then), and the interface size.
///
/// Whatever keeps a measurement of text must keep it under this number, so
/// that no measurement outlasts a change of any of the four (the module's
/// documentation, "Nothing measured outlasts a change", and, for the
/// stores that do not yet, "Where the rule is not kept yet").
pub(crate) fn in_force() -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    interface_font().hash(&mut hasher);
    monospace_font().hash(&mut hasher);
    font_system()
        .read()
        .map(|fonts| fonts.version())
        .unwrap_or_default()
        .hash(&mut hasher);
    interface_size().hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
#[path = "text_style_tests.rs"]
pub(crate) mod tests;
