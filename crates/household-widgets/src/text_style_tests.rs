// SPDX-License-Identifier: GPL-3.0-only

//! The type scale's tests: the scale as a table, a text made from a style
//! laid out at the style's numbers, and that what the module keeps does not
//! outlast what it was measured under.

use super::*;
use crate::test_renderer::renderer;
use cosmic::Element;

/// The interface size for this thread until the guard is dropped, and then
/// what it was before.
pub(crate) struct WithInterfaceSize(InterfaceSize);

impl WithInterfaceSize {
    pub(crate) fn set(size: InterfaceSize) -> Self {
        let was = interface_size();
        set_interface_size(size);
        Self(was)
    }
}

impl Drop for WithInterfaceSize {
    fn drop(&mut self) {
        set_interface_size(self.0);
    }
}

/// The interface font for this thread until the guard is dropped.
pub(crate) struct WithFont;

impl WithFont {
    pub(crate) fn set(font: Font) -> Self {
        INTERFACE_FONT.with(|kept| *kept.borrow_mut() = Some(font));
        Self
    }
}

impl Drop for WithFont {
    fn drop(&mut self) {
        INTERFACE_FONT.with(|kept| *kept.borrow_mut() = None);
    }
}

/// The monospace font for this thread until the guard is dropped.
pub(crate) struct WithMonospace;

impl WithMonospace {
    pub(crate) fn set(font: Font) -> Self {
        MONOSPACE_FONT.with(|kept| *kept.borrow_mut() = Some(font));
        Self
    }
}

impl Drop for WithMonospace {
    fn drop(&mut self) {
        MONOSPACE_FONT.with(|kept| *kept.borrow_mut() = None);
    }
}

const STYLES: [TextStyle; 7] = [
    TextStyle::PageTitle,
    TextStyle::SectionHeading,
    TextStyle::Interface,
    TextStyle::InterfaceEmphasised,
    TextStyle::Caption,
    TextStyle::CaptionEmphasised,
    TextStyle::Monospace,
];

fn bold() -> Font {
    Font {
        weight: Weight::Bold,
        ..Font::default()
    }
}

/// The size `text` is laid out at, on one line, as a view lays it out.
fn laid_out(text: widget::Text<'static, cosmic::Theme, cosmic::Renderer>) -> Size {
    laid_out_with(text, &crate::test_renderer::renderer())
}

/// The size `text` is laid out at with `renderer`, on one line, as a view
/// lays it out.
fn laid_out_with(
    text: widget::Text<'static, cosmic::Theme, cosmic::Renderer>,
    renderer: &cosmic::Renderer,
) -> Size {
    let mut text = Some(text);
    crate::layout::measure_element_in(
        || -> Element<'static, ()> { text.take().expect("built once").into() },
        renderer,
        Size::INFINITE,
        true,
    )
}

// The scale, as the module's documentation gives it: every style at each
// of the three interface sizes, size over line.
#[test]
fn the_scale_is_the_designs_at_every_interface_size() {
    use TextStyle::*;
    // Page title, section heading, interface, caption.
    let table = [
        (14, [(20.0, 26.0), (16.0, 22.0), (14.0, 20.0), (12.0, 18.0)]),
        (16, [(22.0, 28.0), (18.0, 24.0), (16.0, 22.0), (14.0, 20.0)]),
        (18, [(24.0, 30.0), (20.0, 26.0), (18.0, 24.0), (16.0, 22.0)]),
    ];
    assert_eq!(
        InterfaceSize::ALL.map(InterfaceSize::pixels),
        table.map(|(pixels, _)| pixels)
    );
    for (pixels, [title, heading, interface, caption]) in table {
        let size = InterfaceSize::from_pixels(pixels).expect("one of the three");
        let _size = WithInterfaceSize::set(size);
        let of = |style: TextStyle| (style.size(), style.line());
        assert_eq!(of(PageTitle), title, "page title at {pixels}");
        assert_eq!(of(SectionHeading), heading, "section heading at {pixels}");
        assert_eq!(of(Interface), interface, "interface at {pixels}");
        assert_eq!(of(InterfaceEmphasised), interface, "emphasised at {pixels}");
        assert_eq!(of(Monospace), interface, "monospace at {pixels}");
        assert_eq!(of(Caption), caption, "caption at {pixels}");
        assert_eq!(
            of(CaptionEmphasised),
            caption,
            "caption emphasised at {pixels}"
        );
        for style in STYLES {
            assert_eq!(
                style.line_height(),
                LineHeight::Absolute(Pixels(style.line())),
                "{style:?} at {pixels}"
            );
        }
    }
}

// A text of a style takes its size, its line and its font from the style,
// and nothing from the renderer it is laid out with. A renderer has a text
// size and a font of its own, which a text that names neither is set in:
// the tests' renderer is at 14 px in the default font. Under a renderer at
// 28 px, and under one whose default font is bold, a styled text is as
// wide and as high as under the tests' own, at every interface size, for
// every style. The interface size is therefore not the renderer's text
// size, and a width measured for a style holds whichever renderer draws it.
#[test]
fn a_styled_text_is_the_same_size_under_another_renderer() {
    const WORDS: &str = "Reading column 0123";
    let renderer = |font: Font, size: f32| {
        crate::test_fonts::renderer_with(font, size).expect("a headless tiny-skia renderer")
    };
    let own = renderer(Font::default(), 14.0);
    let others = [
        ("at 28 px", renderer(Font::default(), 28.0)),
        ("in bold", renderer(bold(), 14.0)),
    ];
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for style in STYLES {
            let laid = laid_out_with(style.text(WORDS), &own);
            assert_eq!(
                laid,
                Size::new(style.width_of(WORDS), style.line()),
                "{style:?} at {size:?}"
            );
            for (which, other) in &others {
                assert_eq!(
                    laid_out_with(style.text(WORDS), other),
                    laid,
                    "{style:?} at {size:?}, under a renderer {which}"
                );
            }
        }
    }
    // What is compared is a size the renderer could have changed: a text
    // that names no size is higher and wider at 28 px than at 14.
    let unsized_text = || widget::text(WORDS);
    let (at_14, at_28) = (
        laid_out_with(unsized_text(), &own),
        laid_out_with(unsized_text(), &others[0].1),
    );
    assert!(at_28.height > at_14.height && at_28.width > at_14.width);
}

// An icon beside a text: letter-sized is the size and 2, line-sized the
// line; with Interface 16 and 20, 18 and 22, 20 and 24. Both are even at
// every style and size, and line-sized is the even size below a line that
// is not even.
#[test]
fn an_icons_two_sizes_are_functions_of_the_style() {
    for (size, letter, line) in [
        (InterfaceSize::Fourteen, 16, 20),
        (InterfaceSize::Sixteen, 18, 22),
        (InterfaceSize::Eighteen, 20, 24),
    ] {
        let _size = WithInterfaceSize::set(size);
        assert_eq!(TextStyle::Interface.letter_sized(), letter, "{size:?}");
        assert_eq!(TextStyle::Interface.line_sized(), line, "{size:?}");
        for style in STYLES {
            assert_eq!(f32::from(style.letter_sized()), style.size() + 2.0);
            assert_eq!(f32::from(style.line_sized()), style.line());
            assert_eq!(style.letter_sized() % 2, 0, "{style:?} at {size:?}");
            assert_eq!(style.line_sized() % 2, 0, "{style:?} at {size:?}");
        }
    }
}

// Regular and semibold, and no other weight; the monospace font for
// Monospace alone.
#[test]
fn a_style_is_regular_or_semibold_in_the_interface_font_or_monospace() {
    use TextStyle::*;
    let interface = interface_font();
    let semibold = Font {
        weight: Weight::Semibold,
        ..interface
    };
    assert_eq!(interface.weight, Weight::Normal);
    for style in [Interface, Caption] {
        assert_eq!(style.font(), interface, "{style:?}");
    }
    for style in [
        PageTitle,
        SectionHeading,
        InterfaceEmphasised,
        CaptionEmphasised,
    ] {
        assert_eq!(style.font(), semibold, "{style:?}");
    }
    assert_eq!(Monospace.font(), monospace_font());
    assert_ne!(monospace_font(), interface);
    // The fonts are read when asked for, not once.
    let _font = WithFont::set(bold());
    assert_eq!(Interface.font(), bold());
    assert_eq!(InterfaceEmphasised.font().weight, Weight::Semibold);
}

// The three sizes, and no other: at each, every size and line of the scale
// is an even whole pixel, which at 12 the caption's (10 on 15) is not.
#[test]
fn the_interface_size_is_one_of_three() {
    assert_eq!(InterfaceSize::default(), InterfaceSize::Fourteen);
    for size in InterfaceSize::ALL {
        assert_eq!(InterfaceSize::from_pixels(size.pixels()), Some(size));
    }
    let named = (0..=u8::MAX)
        .filter(|pixels| InterfaceSize::from_pixels(*pixels).is_some())
        .collect::<Vec<_>>();
    assert_eq!(named, [14, 16, 18]);
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for style in STYLES {
            assert_eq!(style.size() % 2.0, 0.0, "{style:?} at {size:?}");
            assert_eq!(style.line() % 2.0, 0.0, "{style:?} at {size:?}");
        }
    }
}

// One for a thread: 14 where nothing was set, and a thread that sets it
// changes no other.
#[test]
fn the_interface_size_is_kept_for_a_thread() {
    let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
    assert_eq!(interface_size(), InterfaceSize::Eighteen);
    let other = std::thread::spawn(|| {
        let at_start = interface_size();
        set_interface_size(InterfaceSize::Sixteen);
        (at_start, interface_size(), TextStyle::Interface.size())
    })
    .join()
    .expect("the thread ends");
    assert_eq!(
        other,
        (InterfaceSize::Fourteen, InterfaceSize::Sixteen, 16.0)
    );
    assert_eq!(interface_size(), InterfaceSize::Eighteen);
    assert_eq!(TextStyle::Interface.size(), 18.0);
}

// A text made from a style is laid out one line of the style high, and as
// wide as the style says the text is: at every interface size, for every
// style.
#[test]
fn a_text_is_laid_out_at_its_styles_line_and_width() {
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for style in STYLES {
            let laid = laid_out(style.text("Reading column 0123"));
            assert_eq!(laid.height, style.line(), "{style:?} at {size:?}");
            assert_eq!(
                laid.width,
                style.width_of("Reading column 0123"),
                "{style:?} at {size:?}"
            );
        }
    }
    assert_eq!(TextStyle::Interface.width_of(""), 0.0);
}

// A text of a style is shaped in full, whatever the build's default is: its
// measured width is the width of a text in spans, which the toolkit always
// shapes in full. The words are ones a font kerns ("AV", "To", "Wa"), where
// a text set glyph by glyph comes out another width.
#[test]
fn a_text_is_shaped_in_full_whatever_the_builds_default() {
    const WORDS: &str = "AVATAR Toward Wave";
    for style in STYLES {
        let span: cosmic::iced::widget::text::Span<'static, (), Font> =
            cosmic::iced::widget::text::Span::new(WORDS).font(style.font());
        let mut spans = Some(
            cosmic::iced::widget::rich_text([span])
                .size(style.size())
                .line_height(style.line_height())
                .wrapping(text::Wrapping::None),
        );
        let renderer = renderer();
        let in_spans = crate::layout::measure_element_in(
            || -> Element<'static, ()> { spans.take().expect("built once").into() },
            &renderer,
            Size::INFINITE,
            true,
        );
        assert_eq!(style.width_of(WORDS), in_spans.width, "{style:?}");
        assert_eq!(
            laid_out(style.text(WORDS)).width,
            in_spans.width,
            "{style:?}"
        );
        assert_eq!(style.shaping(), text::Shaping::Advanced);
    }
}

// Monospace is set in a monospace font: the test fonts have one
// (`test_fonts`), so a narrow letter is as wide as a wide one, which it
// is not in the interface font.
#[test]
fn monospace_text_is_set_in_a_monospace_font() {
    let narrow = TextStyle::Monospace.width_of("iiiiiiii");
    let wide = TextStyle::Monospace.width_of("mmmmmmmm");
    assert!(narrow > 0.0);
    assert_eq!(narrow, wide);
    assert!(TextStyle::Interface.width_of("iiiiiiii") < TextStyle::Interface.width_of("mmmmmmmm"));
}

// `in_force` is another number when the interface size, the interface font
// or the monospace font is another, and the same number when they are the
// same again. (A font that is loaded is `tests/fonts_loaded.rs`: the font
// system is one for the process.)
#[test]
fn what_is_in_force_changes_with_the_size_and_the_fonts() {
    let at_start = in_force();
    assert_eq!(in_force(), at_start);
    let mut seen = vec![at_start];
    for size in [InterfaceSize::Sixteen, InterfaceSize::Eighteen] {
        let _size = WithInterfaceSize::set(size);
        seen.push(in_force());
    }
    {
        let _font = WithFont::set(bold());
        seen.push(in_force());
    }
    {
        let _font = WithMonospace::set(bold());
        seen.push(in_force());
    }
    for (index, one) in seen.iter().enumerate() {
        assert!(!seen[..index].contains(one), "{seen:?}");
    }
    assert_eq!(in_force(), at_start);
}

// A width is measured once and kept, and measured again when what it was
// measured under is no longer in force: the interface size, a font.
#[test]
fn a_kept_width_does_not_outlast_what_it_was_measured_under() {
    let measured = |style: TextStyle| {
        let before = WIDTHS_MEASURED.get();
        let width = style.width_of("Show the reading column");
        (width, WIDTHS_MEASURED.get() - before)
    };
    let (at_14, _) = measured(TextStyle::Interface);
    assert_eq!(measured(TextStyle::Interface), (at_14, 0));
    // Another style is another width.
    let (emphasised, times) = measured(TextStyle::InterfaceEmphasised);
    assert_eq!(times, 1);
    assert!(emphasised > at_14);
    assert_eq!(measured(TextStyle::InterfaceEmphasised), (emphasised, 0));
    {
        let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
        let (at_18, times) = measured(TextStyle::Interface);
        assert_eq!(times, 1);
        assert!(at_18 > at_14, "{at_18} {at_14}");
        assert_eq!(measured(TextStyle::Interface), (at_18, 0));
    }
    // Back at 14 it is measured again, and is what it was.
    assert_eq!(measured(TextStyle::Interface), (at_14, 1));
    {
        let _font = WithFont::set(bold());
        let (in_bold, times) = measured(TextStyle::Interface);
        assert_eq!(times, 1);
        assert!(in_bold > at_14, "{in_bold} {at_14}");
    }
    assert_eq!(measured(TextStyle::Interface), (at_14, 1));
}

// The store of widths is bounded: when it holds `WIDTHS_KEPT` it starts
// again, so the width measured first is measured once more after that many
// others, and not before.
#[test]
fn the_kept_widths_are_bounded() {
    let measured = |text: &str| {
        let before = WIDTHS_MEASURED.get();
        let _ = TextStyle::Interface.width_of(text);
        WIDTHS_MEASURED.get() - before
    };
    assert_eq!(measured("first"), 1);
    for n in 1..WIDTHS_KEPT {
        assert_eq!(measured(&format!("{n}")), 1);
    }
    // The store is full, and the first is still in it.
    assert_eq!(measured("first"), 0);
    // One more starts it again.
    assert_eq!(measured("one more"), 1);
    assert_eq!(measured("first"), 1);
    assert_eq!(measured("first"), 0);
}

// A measurement, not a test: what shaping a text in full costs against the
// build's default, for text that is all ASCII. It asserts nothing and
// prints its times; run it with `--ignored --nocapture`, in the profile an
// application is built in (`--release`) as well as in the tests' own.
//
// 2,000 labels, each a title of about 30 characters in the Interface style
// and a detail of about 60 in the Caption style, all different. Each text is
// shaped and measured once as the toolkit shapes a text of one line with
// all its room, by the default (`Shaping::default()`, which without the
// build's `advanced-shaping` sets an ASCII text glyph by glyph) and in full
// (`Shaping::Advanced`), twice over in turn, so that whichever goes first
// is not the only one to pay for what the font system loads. Then the same
// texts are asked of `width_of`, twice: the first time it shapes and keeps,
// the second it finds what it kept.
#[test]
#[ignore = "a measurement: prints times, asserts nothing"]
fn the_cost_of_shaping_in_full() {
    use std::time::Instant;
    const WORDS: [&str; 24] = [
        "Reading",
        "column",
        "width",
        "Keep",
        "conversations",
        "Follow",
        "the",
        "system",
        "theme",
        "Show",
        "hidden",
        "files",
        "Wrap",
        "long",
        "lines",
        "Open",
        "links",
        "in",
        "a",
        "new",
        "window",
        "Default",
        "profile",
        "after",
    ];
    // Different words in a different order for each label, with its number,
    // to about `length` characters.
    let words = |seed: usize, length: usize| {
        let mut text = format!("{seed}");
        let mut next = seed;
        while text.len() < length {
            next = next.wrapping_mul(31).wrapping_add(7);
            text.push(' ');
            text.push_str(WORDS[next % WORDS.len()]);
        }
        text
    };
    let titles: Vec<String> = (0..2000).map(|n| words(n, 30)).collect();
    let details: Vec<String> = (0..2000).map(|n| words(n + 5000, 60)).collect();
    let mean =
        |texts: &[String]| texts.iter().map(String::len).sum::<usize>() as f32 / texts.len() as f32;
    println!(
        "titles: {} of {:.1} characters; details: {} of {:.1}; default shaping of this build: {:?}",
        titles.len(),
        mean(&titles),
        details.len(),
        mean(&details),
        text::Shaping::default(),
    );
    // What the font system loads once, whichever shaping asks first.
    let _ = renderer();
    for shaping in [text::Shaping::default(), text::Shaping::Advanced] {
        for style in [TextStyle::Interface, TextStyle::Caption] {
            let warm = text::Text {
                shaping,
                ..style.plain("Warm the fonts 0123456789")
            };
            let _ = <cosmic::Renderer as text::Renderer>::Paragraph::with_text(warm);
        }
    }
    let shaped = |shaping: text::Shaping| {
        let started = Instant::now();
        let mut sum = 0.0;
        for (style, texts) in [
            (TextStyle::Interface, &titles),
            (TextStyle::Caption, &details),
        ] {
            for content in texts {
                let value = text::Text {
                    shaping,
                    ..style.plain(content.as_str())
                };
                sum += <cosmic::Renderer as text::Renderer>::Paragraph::with_text(value)
                    .min_bounds()
                    .width;
            }
        }
        (started.elapsed(), sum)
    };
    for round in 1..=2 {
        let (by_default, default_sum) = shaped(text::Shaping::default());
        let (in_full, full_sum) = shaped(text::Shaping::Advanced);
        println!(
            "round {round}: 4000 texts shaped once: by the default {by_default:.2?} (widths sum {default_sum:.0}), in full {in_full:.2?} (widths sum {full_sum:.0})"
        );
    }
    // The stores: `width_of` keeps up to `WIDTHS_KEPT` widths, which these
    // 4,000 are within.
    let asked = || {
        let started = Instant::now();
        let mut sum = 0.0;
        for content in &titles {
            sum += TextStyle::Interface.width_of(content);
        }
        for content in &details {
            sum += TextStyle::Caption.width_of(content);
        }
        (started.elapsed(), sum)
    };
    let before = WIDTHS_MEASURED.get();
    let (first, _) = asked();
    let measured = WIDTHS_MEASURED.get() - before;
    let (second, _) = asked();
    let again = WIDTHS_MEASURED.get() - before - measured;
    println!(
        "width_of, 4000 texts: first ask {first:.2?} ({measured} shaped), second ask {second:.2?} ({again} shaped)"
    );
}

/// How many rows of pixels `element` inks all the way across a run of
/// `across` pixels, drawn white on black: a line under a text is such a
/// row, and the letters of a text make none
fn rows_inked_across(element: Element<'static, ()>, across: f32) -> usize {
    use cosmic::iced::advanced::renderer::{Headless, Style};
    use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
    use cosmic::iced::{Color, mouse};
    let mut renderer = renderer();
    let (wide, high) = (240u32, 48u32);
    let mut ui = UserInterface::build(
        element,
        Size::new(wide as f32, high as f32),
        Cache::default(),
        &mut renderer,
    );
    ui.draw(
        &mut renderer,
        &cosmic::Theme::default(),
        &Style {
            text_color: Color::WHITE,
            ..Style::default()
        },
        mouse::Cursor::Unavailable,
    );
    let pixels = renderer.screenshot(Size::new(wide, high), 1.0, Color::BLACK);
    pixels
        .chunks(4 * wide as usize)
        .filter(|row| {
            let (mut run, mut longest) = (0usize, 0usize);
            for pixel in row.chunks(4) {
                if pixel.iter().take(3).any(|channel| *channel > 0) {
                    run += 1;
                    longest = longest.max(run);
                } else {
                    run = 0;
                }
            }
            longest as f32 >= 0.9 * across
        })
        .count()
}

/// A text of a style, underlined, has a line under it as wide as its
/// words, and the same text not underlined has none: the label of a
/// Tertiary action and a menu's "Show more" are told from other text by it
#[test]
fn an_underlined_text_has_a_line_under_it() {
    let words = "Learn more";
    for style in [TextStyle::Interface, TextStyle::InterfaceEmphasised] {
        let across = style.width_of(words);
        assert_eq!(rows_inked_across(style.text(words).into(), across), 0);
        assert!(rows_inked_across(style.underlined(words.into()).into(), across) >= 1);
    }
}

/// One line that a widget draws itself is the toolkit's own text of the style, to
/// the pixel, at each interface size: whole in its room, and with an ellipsis
/// where it has not enough
#[test]
fn one_line_is_drawn_as_the_toolkits_own_text_is() {
    use cosmic::iced::advanced::renderer::Headless;
    use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit, Wrapping};
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, Renderer as _, layout, renderer::Style};
    use cosmic::iced::{Color, Point, Rectangle, mouse};
    let mut renderer = renderer();
    let page = Size::new(240, 48);
    let words = "Heather and bracken";
    let whole = Rectangle::with_size(Size::new(240.0, 48.0));
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let style = TextStyle::InterfaceEmphasised;
        let mut line = OneLine::default();
        for room in [240.0, style.width_of(words), 80.0] {
            line.set(style, words, room);
            renderer.reset(whole);
            line.draw(&mut renderer, Point::ORIGIN, Color::WHITE, whole);
            let own = renderer.screenshot(page, 1.0, Color::BLACK);
            let mut text: Element<'_, ()> = style
                .text(words)
                .wrapping(Wrapping::None)
                .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
                .into();
            let mut tree = Tree::new(text.as_widget());
            let limits = layout::Limits::new(Size::ZERO, Size::new(room, 48.0));
            let node = (text.as_widget_mut()).layout(&mut tree, &renderer, &limits);
            let inherited = Style {
                text_color: Color::WHITE,
                ..Style::default()
            };
            renderer.reset(whole);
            text.as_widget().draw(
                &tree,
                &mut renderer,
                &cosmic::Theme::default(),
                &inherited,
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &whole,
            );
            let toolkits = renderer.screenshot(page, 1.0, Color::BLACK);
            assert!(own == toolkits, "{size:?} in {room}");
        }
    }
}
