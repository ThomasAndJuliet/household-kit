// SPDX-License-Identifier: GPL-3.0-only

//! The content boxes: what household-kit's content model
//! (`household-content`) looks like on screen: the inline text box and the
//! formula box.
//!
//! - [`InlineText`] ([`inline_text`]): one box for every run of inline text
//!   that is not a document — a tab's title, a list row's title, a label. Its
//!   content is an [`InlineContent`], read with the same inline rules as a
//!   message's text: emphasis, code spans, links, maths. In a one-line control
//!   a block's syntax stays as written and a link is drawn as text. It is one
//!   line ([`Lines::One`]), at most a number of lines, or as many as its text
//!   wraps to; a limited box ends in an ellipsis that never falls inside a
//!   formula, and reports the loss.
//! - [`Formula`] ([`formula`], [`display_formula`]): LaTeX set by RaTeX, in
//!   a line of text with its baseline, or as a display block that fits its
//!   width. A formula that can't be set shows its source as written, in the
//!   error tone.
//!
//! Both are queryable boxes under [`crate::layout`]'s contract: their
//! sizes, baselines and losses are pure queries of prepared content at an
//! offered width ([`InlineText::metrics`], [`Formula::metrics`]), and
//! [`InlineText::child`] and [`Formula::child`] put them in a layout. Each
//! reports what it actually draws, not its layout box: a native traversal
//! sees the text's or formula's own bounds
//! ([`Operation::text`](cosmic::iced::advanced::widget::Operation::text)),
//! which is what an information card anchors to.
//!
//! **Formulas on whole pixels.** wgpu rasterises an SVG to `ceil(scale ×
//! size)` pixels and draws it in a quad whose corners it rounds, with the
//! nearest texel; where the quad comes out a pixel smaller than the raster,
//! a middle row of the formula is never drawn, and that row can be a bar of
//! its "=" (Cerea's fix `d50e53ab`). Every formula here is drawn through
//! [`on_pixels`], at every scale.
//!
//! A box's type is a style of the type scale
//! ([`TextStyle`](crate::text_style::TextStyle)): its size, its line and
//! its font, at the interface size in force. Hosts never pass sizes or
//! formula scales. A formula and a code span inside a styled text are
//! sized by `household-type` from the style's size (`maths.scale`,
//! `inline_code_size`): the one size derived outside the type module. Code
//! is in the `Monospace` style's font.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU16;
use std::ops::Range;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::LocalKey;

use cosmic::Renderer;
use cosmic::font::Font;
use cosmic::iced::advanced::graphics::text::cosmic_text::{self, Attrs, Buffer, Metrics, Shaping};
use cosmic::iced::advanced::graphics::text::{font_system, to_attributes};
use cosmic::iced::advanced::svg;
use cosmic::iced::core::svg::Renderer as _;
use cosmic::iced::{Color, Rectangle, Size};

pub use household_content::inline::{InlineContent, InlineRun};

use crate::text_style::TextStyle;
use household_tones::Meaning;

#[path = "content_formula.rs"]
mod formula_box;
#[path = "content_inline.rs"]
mod inline_box;

pub use formula_box::{Formula, FormulaMetrics, display_formula, formula};
#[cfg(test)]
pub(crate) use inline_box::inline_words_for_tests;
pub use inline_box::{InlineMetrics, InlineText, LineMetrics, inline_text, inline_text_shared};

/// The information a shortened inline text loses, in its source reports
/// (`layout::Child::report_information`): its full text belongs in the
/// information card
pub const TEXT: crate::layout::InformationId = crate::layout::InformationId("content.text");

/// The views' typography this box shares (household rule 33's defaults):
/// formulas' size against the text, and how far a line grows for one
pub(crate) fn style() -> household_type::Style {
    household_type::text()
}

/// How many lines an inline text may take
///
/// A count of lines is at least one by its type, so there is nothing for a
/// box to refuse when it is given one. A count that is written out is a
/// constant, and one of nought does not compile:
///
/// ```
/// use household_widgets::content::Lines;
/// use std::num::NonZeroU16;
///
/// const TWO: NonZeroU16 = NonZeroU16::new(2).unwrap();
/// let lines = Lines::AtMost(TWO);
/// ```
///
/// A bare number is not a count, whatever it is:
///
/// ```compile_fail,E0308
/// use household_widgets::content::Lines;
///
/// let lines = Lines::AtMost(0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lines {
    /// One line, never wrapped: a tab's or a row's title. Its formulas are
    /// scaled down to fit the line (D3); what does not fit ends in an
    /// ellipsis
    #[default]
    One,
    /// Wrapped onto at most this many lines, the last ending in an ellipsis
    /// if the text goes on
    AtMost(NonZeroU16),
    /// Wrapped onto as many lines as it needs; a line holding a tall
    /// formula grows, keeping the text's baseline centred
    Unlimited,
}

/// `bounds` on whole pixels, in a window of `scale` physical pixels to a
/// logical one: its corners rounded to pixels, its size the raster's.
///
/// wgpu rasterises an SVG to `ceil(scale × size)` pixels, rounds the corners
/// of the quad it draws it in to whole pixels and takes the nearest texel,
/// so a size between pixels can give a quad a pixel smaller than the raster,
/// and then the raster's middle row or column is never drawn. A formula's
/// middle row can be the upper bar of its "=", which then reads "−". With
/// the whole size the raster's, every pixel of it is drawn (Cerea's
/// `math::on_pixels`, `d50e53ab`).
pub fn on_pixels(bounds: Rectangle, scale: f32) -> Rectangle {
    let whole = |at: f32| (at * scale).round() / scale;
    let size = |length: f32| {
        let pixels = (length * scale).ceil();
        let length = pixels / scale;
        // Dividing can land just over: wgpu would round that up a pixel
        if (length * scale).ceil() > pixels {
            length.next_down()
        } else {
            length
        }
    };
    Rectangle {
        x: whole(bounds.x),
        y: whole(bounds.y),
        width: size(bounds.width),
        height: size(bounds.height),
    }
}

/// A formula set by RaTeX at one size, in black: drawn in any colour by
/// tinting (`Svg::color`), as a formula has one colour
#[derive(Debug)]
pub(crate) struct Set {
    handle: svg::Handle,
    pub width: f32,
    pub height: f32,
    /// From the top to the baseline
    pub baseline: f32,
    pub latex: String,
    pub display: bool,
}

/// The clear margin `household_content::math::draw` leaves around every
/// formula, in pixels: not ink, so it need not fit in a line
pub(crate) const PAD: f32 = 1.0;

/// The most SVG the formula cache holds, in bytes
const FORMULA_BUDGET: usize = 16 << 20;

static FORMULAS: LazyLock<Mutex<household_content::math::FormulaCache<Set>>> =
    LazyLock::new(|| Mutex::new(household_content::math::FormulaCache::new(FORMULA_BUDGET)));

/// Sizes go to the cache in quarter pixels: set them there
pub(crate) fn quarter(size: f32) -> f32 {
    (size * 4.0).round() / 4.0
}

/// `latex` set at `size` pixels per em (in quarters), from the cache, or
/// why it can't be. RaTeX takes well under a millisecond, so this is done
/// while laying out
pub(crate) fn set(latex: &str, display: bool, size: f32) -> Result<Arc<Set>, String> {
    use household_content::math::{FormulaKey, draw};
    let size = quarter(size).max(0.25);
    let key = FormulaKey::new(latex, display, size, [0, 0, 0]);
    let mut cache = FORMULAS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = cache.get(&key) {
        return found;
    }
    let result = draw(latex, display, size, [0, 0, 0]);
    let bytes = result.as_ref().map_or(0, |drawn| drawn.svg.len());
    let result = result.map(|drawn| {
        Arc::new(Set {
            handle: svg::Handle::from_memory(drawn.svg.into_bytes()),
            width: drawn.width,
            height: drawn.height,
            baseline: drawn.baseline,
            latex: latex.to_string(),
            display,
        })
    });
    cache.insert(key, result.clone(), bytes);
    result
}

/// `formula` drawn in `bounds` (logical, as laid out) on whole pixels, in
/// `color`
pub(crate) fn draw_formula(
    renderer: &mut Renderer,
    formula: &Set,
    bounds: Rectangle,
    clip: Rectangle,
    scale: f32,
    color: Color,
) {
    let drawn = on_pixels(bounds, scale);
    testing::note(formula, bounds, drawn, scale);
    renderer.draw_svg(
        svg::Svg::new(formula.handle.clone()).color(color),
        drawn,
        clip,
    );
}

/// The error tone a formula's source is shown in when it can't be set
pub(crate) fn error_color() -> Color {
    let theme = cosmic::theme::active();
    crate::meaning::tones(Meaning::Failure, crate::look::page(&theme), &theme).text
}

/// Shaped text kept across rebuilds of the same view, so that a title is
/// shaped once, not on every frame: by everything the shaping depends on
///
/// It is asked through [`kept_or_made`].
pub(crate) struct ShapingCache<T> {
    entries: HashMap<u64, Arc<T>>,
}

/// How many shaped texts a thread keeps before starting again
const SHAPED_KEPT: usize = 512;

impl<T> ShapingCache<T> {
    pub(crate) fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    fn keep(&mut self, key: u64, made: Arc<T>) {
        if self.entries.len() >= SHAPED_KEPT {
            self.entries.clear();
        }
        self.entries.insert(key, made);
    }
}

/// What this thread's `store` has under `key`, or what `make` makes, which
/// is then kept there.
///
/// The store is borrowed to look and again to keep, and not while `make`
/// runs, so making one thing may ask for another of the same store and no
/// caller can meet it borrowed. The thread may be ending and the store gone.
/// Nothing here fails: in either case what was asked for would be made and
/// not kept, as [`TextStyle::width_of`] does with its own store.
pub(crate) fn kept_or_made<T>(
    store: &'static LocalKey<RefCell<ShapingCache<T>>>,
    key: u64,
    make: impl FnOnce() -> T,
) -> Arc<T> {
    let found = store.try_with(|store| store.try_borrow().ok()?.entries.get(&key).cloned());
    if let Ok(Some(found)) = found {
        return found;
    }
    let made = Arc::new(make());
    let _ = store.try_with(|store| {
        if let Ok(mut store) = store.try_borrow_mut() {
            store.keep(key, made.clone());
        }
    });
    made
}

/// A key for everything shaping depends on besides the caller's own:
/// what text is set in (`text_style::in_force`: the interface and
/// monospace fonts, the fonts loaded and the interface size) and the error
/// tone
pub(crate) fn shaping_key(hasher: &mut impl Hasher) {
    crate::text_style::in_force().hash(hasher);
    error_color().into_rgba8().hash(hasher);
}

/// A buffer of `spans`, shaped `wrap`ped at `width`
#[cfg_attr(
    not(test),
    expect(
        clippy::string_slice,
        reason = "the content crate's types: what a range or a leaf is of"
    )
)]
pub(crate) fn shape_spans(
    text: &str,
    spans: &[(Range<usize>, Attrs<'static>)],
    base: &Attrs<'static>,
    metrics: Metrics,
    width: Option<f32>,
    wrap: cosmic_text::Wrap,
) -> Buffer {
    #[cfg(any(test, feature = "spec"))]
    crate::test_fonts::pin();
    let mut fonts = font_system().write().unwrap_or_else(|p| p.into_inner());
    let mut buffer = Buffer::new_empty(metrics);
    buffer.set_size(width, None);
    buffer.set_wrap(wrap);
    buffer.set_rich_text(
        spans
            .iter()
            .map(|(range, attrs)| (&text[range.clone()], attrs.clone())),
        base,
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(fonts.raw(), false);
    buffer
}

/// A font's attributes, as the text renderer sets them
pub(crate) fn attrs(font: Font) -> Attrs<'static> {
    to_attributes(font)
}

/// What the boxes draw, for tests through the real renderer: recorded on
/// this thread while [`testing::record`] runs.
#[doc(hidden)]
pub mod testing {
    use super::*;

    /// A formula drawn
    #[derive(Clone, Debug, PartialEq)]
    pub struct DrawnFormula {
        pub latex: String,
        pub display: bool,
        /// Where it was laid out, before going on whole pixels
        pub requested: Rectangle,
        /// Where it was drawn
        pub bounds: Rectangle,
        /// Its ink as laid out: `requested` without its clear margin
        pub ink: Rectangle,
        /// The baseline of it as laid out, from the top of `requested`
        pub baseline: f32,
        /// The window's physical pixels to a logical one
        pub scale: f32,
    }

    thread_local! {
        static DRAWN: RefCell<Option<Vec<DrawnFormula>>> = const { RefCell::new(None) };
    }

    /// What `run` drew, in the order drawn
    pub fn record<R>(run: impl FnOnce() -> R) -> (R, Vec<DrawnFormula>) {
        let outer = DRAWN.with(|drawn| drawn.borrow_mut().replace(Vec::new()));
        let result = run();
        let drawn = DRAWN.with(|drawn| std::mem::replace(&mut *drawn.borrow_mut(), outer));
        (result, drawn.unwrap_or_default())
    }

    pub(crate) fn note(formula: &Set, requested: Rectangle, bounds: Rectangle, scale: f32) {
        DRAWN.with(|drawn| {
            if let Some(drawn) = drawn.borrow_mut().as_mut() {
                drawn.push(DrawnFormula {
                    latex: formula.latex.clone(),
                    display: formula.display,
                    requested,
                    bounds,
                    ink: Rectangle::new(
                        cosmic::iced::Point::new(requested.x + PAD, requested.y + PAD),
                        Size::new(requested.width - 2.0 * PAD, requested.height - 2.0 * PAD),
                    ),
                    baseline: formula.baseline * requested.height / formula.height,
                    scale,
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::Point;

    /// However a scale divides, the size wgpu rasterises is the size drawn
    /// (Cerea's `on_pixels_gives_the_raster_size_at_any_scale`)
    #[test]
    fn on_pixels_gives_the_raster_size_at_any_scale() {
        for scale in [1.0, 1.1, 1.25, 1.33, 1.5, 1.75, 2.0, 2.25, 3.0_f32] {
            for tenth in 1..3000 {
                let length = tenth as f32 / 10.0 + 0.03;
                let bounds = Rectangle::new(
                    Point::new(tenth as f32 * 0.37, tenth as f32 * 0.73),
                    Size::new(length, length),
                );
                let drawn = on_pixels(bounds, scale);
                let raster = (drawn.height * scale).ceil();
                let quad = (scale * (drawn.y + drawn.height)).round_ties_even()
                    - (scale * drawn.y).round_ties_even();
                assert_eq!(raster, quad, "{bounds:?} at {scale}: {drawn:?}");
                assert_eq!(raster, (length * scale).ceil(), "{bounds:?} at {scale}");
            }
        }
    }

    /// The store of shaped texts never fails: what is asked for while the
    /// store is borrowed is made and not kept, making one thing may ask for
    /// another of the same store, and what is kept is made once. No caller
    /// meets the store borrowed, so the test borrows it by hand
    #[test]
    fn a_store_that_cannot_be_had_is_done_without() {
        thread_local! {
            static STORE: RefCell<ShapingCache<u32>> = RefCell::new(ShapingCache::new());
        }
        let made_while_borrowed = STORE.with(|store| {
            let _borrowed = store.borrow_mut();
            kept_or_made(&STORE, 1, || 10)
        });
        assert_eq!(*made_while_borrowed, 10);
        assert_eq!(*kept_or_made(&STORE, 1, || 11), 11, "it was not kept");
        assert_eq!(*kept_or_made(&STORE, 1, || 12), 11, "and this was");
        let outer = kept_or_made(&STORE, 2, || *kept_or_made(&STORE, 3, || 30) + 1);
        assert_eq!((*outer, *kept_or_made(&STORE, 3, || 0)), (31, 30));
    }

    #[test]
    fn formulas_are_set_once_and_failures_kept() {
        let a = set("x^2", false, 15.4).unwrap();
        let b = set("x^2", false, 15.4).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert!(a.baseline > 0.0 && a.baseline < a.height);
        assert!(set(r"\frac{1}{", false, 15.4).is_err());
    }

    /// Shaped text is kept under what text is set in, so it does not
    /// outlast a change of the interface size: asked again it is the kept
    /// one, at another interface size it is shaped anew, and back at the
    /// first it is the one kept from then
    #[test]
    fn shaped_text_does_not_outlast_the_interface_size() {
        use crate::text_style::tests::WithInterfaceSize;
        use crate::view::InterfaceSize;
        let content = InlineContent::literal("Reading column");
        let shaped = || inline_text(&content, TextStyle::Interface).shaped(None);
        let at_14 = shaped();
        assert!(Arc::ptr_eq(&at_14, &shaped()));
        {
            let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
            let at_18 = shaped();
            assert!(!Arc::ptr_eq(&at_14, &at_18));
            assert!(Arc::ptr_eq(&at_18, &shaped()));
        }
        assert!(Arc::ptr_eq(&at_14, &shaped()));
    }

    /// A content box's type is its style's, at every interface size: plain
    /// words on one line are as wide as the style measures them and one
    /// line of the style high, and wrapped onto several lines they are
    /// that many of the style's lines high. A code span is on the style's
    /// line and is its words in the `Monospace` style's font at the size
    /// `household-type` derives from the box's style, with nothing added at
    /// its sides.
    #[test]
    fn a_content_box_is_set_in_its_style() {
        use crate::text_style::tests::WithInterfaceSize;
        const WORDS: &str = "The diameter is bounded by a polynomial in the rank";
        let plain = InlineContent::literal(WORDS);
        const CODE: &str = "diameter_bound";
        const AFTER: &str = " checks it";
        let code = InlineContent::parse(&format!("`{CODE}`{AFTER}"));
        for size in crate::view::InterfaceSize::ALL {
            let _size = WithInterfaceSize::set(size);
            for style in [
                TextStyle::Interface,
                TextStyle::InterfaceEmphasised,
                TextStyle::Caption,
                TextStyle::CaptionEmphasised,
                TextStyle::SectionHeading,
                TextStyle::PageTitle,
                TextStyle::Monospace,
            ] {
                let one = inline_text(&plain, style).metrics(None);
                // A box's width is whole pixels, rounded up
                assert!(
                    (0.0..1.0).contains(&(one.size.width - style.width_of(WORDS))),
                    "{style:?} at {size:?}: {} wide, the style {}",
                    one.size.width,
                    style.width_of(WORDS)
                );
                assert_eq!(one.size.height, style.line(), "{style:?} at {size:?}");
                let wrapped = inline_text(&plain, style)
                    .lines(Lines::Unlimited)
                    .metrics(Some(120.0));
                assert!(wrapped.lines > 2, "{wrapped:?}");
                assert_eq!(
                    wrapped.size.height,
                    wrapped.lines as f32 * style.line(),
                    "{style:?} at {size:?}"
                );
                let span = inline_text(&code, style).metrics(None);
                assert_eq!(span.size.height, style.line(), "{style:?} at {size:?}");
                // The monospace style measures the words at its own size
                let derived = super::style().inline_code_size(style.size());
                let words =
                    TextStyle::Monospace.width_of(CODE) * derived / TextStyle::Monospace.size();
                let wanted = words + style.width_of(AFTER);
                assert!(
                    (-0.01..1.0).contains(&(span.size.width - wanted)),
                    "a code span in {style:?} at {size:?}: {} wide, not {wanted}",
                    span.size.width
                );
            }
        }
    }

    /// The words a source marks strong are in the scale's heavier weight,
    /// semibold: as wide as the emphasised style of that size measures them
    #[test]
    fn strong_words_are_semibold() {
        use crate::text_style::tests::WithInterfaceSize;
        const STRONG: &str = "The diameter is bounded";
        const AFTER: &str = " by a polynomial";
        let content = InlineContent::parse(&format!("**{STRONG}**{AFTER}"));
        for size in crate::view::InterfaceSize::ALL {
            let _size = WithInterfaceSize::set(size);
            for (style, emphasised) in [
                (TextStyle::Interface, TextStyle::InterfaceEmphasised),
                (TextStyle::Caption, TextStyle::CaptionEmphasised),
            ] {
                let width = inline_text(&content, style).metrics(None).size.width;
                let wanted = emphasised.width_of(STRONG) + style.width_of(AFTER);
                assert!(
                    (-0.01..1.0).contains(&(width - wanted)),
                    "{style:?} at {size:?}: {width} wide, not {wanted}"
                );
            }
        }
    }

    /// The margin is the kit's: the same at every size, so a formula twice
    /// the size is twice as wide less one margin each side
    #[test]
    fn the_clear_margin_is_the_kits() {
        let one = set(r"x^2 + y^2 = z^2", false, 16.0).unwrap();
        let two = set(r"x^2 + y^2 = z^2", false, 32.0).unwrap();
        let margin = (2.0 * one.width - two.width) / 2.0;
        assert!((margin - PAD).abs() < 0.01, "{margin}");
    }
}
