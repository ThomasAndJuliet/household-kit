//! The text environment the apps' tests run in, so a width measured here is
//! the width an app draws: the real Open Sans the apps use, loaded as
//! household-test's pinned fonts load it (the same files, in `test-fonts`),
//! and the Noto Sans Mono the toolkit loads for its monospace font (the
//! toolkit's own file), which a text in the Monospace style is set in.
//!
//! Without Open Sans the tests measure the system's fallback font, whose
//! widths differ from Open Sans (labels shaped basic and in full agree in
//! that font and not in this one; a menu whose row turns semibold as its
//! submenu opens grows 2 px in Open Sans, and did not in the fallback).
//!
//! The monospace is regular only, which is the one weight the kit sets it
//! in: the scale's `Monospace` style is regular, and what a content box sets
//! in that font keeps that weight where its source marks it strong
//! (`content_inline.rs`, `made_strong`).
//!
//! The font system is one per process and the tests share it, so nothing
//! may measure text before it is pinned: a test measuring in the fallback
//! font while another pins would see its widths change under it. So it is
//! pinned where text is measured: every test's renderer comes from
//! [`renderer_with`], most by [`renderer`],
//! and what measures with no renderer pins in test builds, and in an
//! application's tests that enable the feature `spec`:
//! `text_style::interface_font` and `monospace_font`, which are asked when
//! a text is made from a style, when a style measures a width, and when a
//! layout pass opens or the content boxes shape (through
//! `text_style::in_force`); and the content boxes' shaping itself. So in
//! such a test a text of a style names a test font from the moment it is
//! made, and the first layout of a view pins the
//! fonts before it measures anything, whoever made its renderer. A text
//! the toolkit makes with no style, laid out by the toolkit alone before
//! any of these is asked, is not pinned.
//!
//! **A process has one pin.** The integration tests include this file as
//! their own module when the feature `spec` is off, since the library then
//! has no pin; with the feature on they use the library's
//! (`spec::renderer`). Two copies in one process would each pin once, and
//! the second would undo whatever a test had done to the fonts after the
//! first.

use cosmic::iced::advanced::graphics::text::{cosmic_text, font_system};
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::{Font, Pixels};
use std::sync::Once;

static PIN: Once = Once::new();

/// Loads Open Sans (regular, semibold, bold) as the sans-serif family and
/// Noto Sans Mono (regular) as the monospace family into the process's font
/// system, and makes them the toolkit's interface and monospace fonts,
/// once. Call before measuring or laying text out
pub(crate) fn pin() {
    PIN.call_once(|| {
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../test-fonts/OpenSans-Regular.ttf").to_vec());
        db.load_font_data(include_bytes!("../test-fonts/OpenSans-Semibold.ttf").to_vec());
        db.load_font_data(include_bytes!("../test-fonts/OpenSans-Bold.ttf").to_vec());
        db.load_font_data(include_bytes!("../test-fonts/NotoSansMono-Regular.ttf").to_vec());
        db.set_sans_serif_family("Open Sans");
        db.set_monospace_family("Noto Sans Mono");
        let mut system = font_system().write().unwrap_or_else(|p| p.into_inner());
        *system.raw() = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
        // The toolkit's two fonts are the ones it ships with, which are the
        // ones loaded above, whatever the desktop of the machine the tests
        // run on is set to. The toolkit reads them from that desktop's
        // configuration; a family the tests have not loaded would be set
        // in whichever loaded family the font system falls back to.
        let shipped = cosmic::config::CosmicTk::default();
        let mut toolkit = cosmic::config::COSMIC_TK
            .write()
            .unwrap_or_else(|p| p.into_inner());
        toolkit.interface_font = shipped.interface_font;
        toolkit.monospace_font = shipped.monospace_font;
    });
}

/// A headless tiny-skia renderer whose default font is `font`, at `size`,
/// made after the test fonts are pinned; `None` where the native tiny-skia
/// renderer cannot be made. This is the one place the kit's tests make a
/// renderer.
///
/// The order is the point. Pinning replaces the font system of the whole
/// process, once, at the first test that asks. A renderer made without it
/// lets a test start in the system's fallback font and be laid out after
/// another thread has pinned: measured in one font and shown in another,
/// which is a difference from no fault of what is tested. A renderer of
/// another font or another size is still a renderer of the pinned process,
/// so it comes from here too.
///
/// Pinning sets the toolkit's interface and monospace fonts, once for the
/// process, and overwrites what they were. A test that wants another
/// interface font pins first, by asking for a renderer, and sets its font
/// after.
pub(crate) fn renderer_with(font: Font, size: f32) -> Option<cosmic::Renderer> {
    pin();
    cosmic::iced::futures::executor::block_on(<cosmic::Renderer as Headless>::new(
        font,
        Pixels(size),
        Some("tiny-skia"),
    ))
}

/// The renderer every test lays out and measures with: [`renderer_with`]
/// the default font, at 14 px. An application's tests have it as
/// `spec::renderer`, behind the feature `spec`, which is why it answers an
/// `Option`: it is library code there, and library code has no panic path.
/// The kit's own tests take it unwrapped, from `test_renderer`.
pub fn renderer() -> Option<cosmic::Renderer> {
    renderer_with(Font::default(), 14.0)
}
