// SPDX-License-Identifier: GPL-3.0-only

//! A width the type scale has measured, and an extent a scrolling list has
//! learned, do not outlast a font that is loaded.
//!
//! A font that arrives late changes the shape of text that fell back to
//! another font until then. Here the process starts with the bold face of
//! the interface font alone, so regular text is set in the bold; then the
//! regular face is loaded, and the same text is another width. Whatever was
//! measured before is wrong from that moment, and the version of the font
//! system, which counts the fonts loaded, is part of what it was kept under
//! (the kit's `text_style::in_force`).
//!
//! This is a file of its own, and so a process of its own, because the
//! font system is one for a process, and it has one test, because two would
//! load fonts under each other. Nothing else may be added to this file.

// The process has one pin of the test fonts. With the feature `spec` the
// library has it, and pins where a style is asked for a font; without the
// feature the library has none, and this file's copy is the one.
#[cfg(not(feature = "spec"))]
#[path = "../src/test_fonts.rs"]
mod test_fonts;
#[cfg(feature = "spec")]
use household_widgets::spec as test_fonts;

use cosmic::iced::advanced::clipboard;
use cosmic::iced::advanced::graphics::text::{cosmic_text, font_system};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Length, Point, Size, mouse};
use cosmic::{Element, Renderer, widget};
use household_widgets::scroll_list::{
    Estimate, EstimateClass, ItemSpec, ListAction, ListChild, ListState, Reveal, scroll_list,
};
use household_widgets::view::{Extent, TextStyle};

struct Board;
impl clipboard::Clipboard for Board {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        None
    }
    fn write(&mut self, _: clipboard::Kind, _: String) {}
}

/// What the caller estimates a line to be high: 30, which a line of
/// interface text never is.
const LINE_ESTIMATE: f32 = 30.0;

/// A thousand lines of text in the Interface style, virtualised.
fn lines(state: &ListState<u64>) -> Element<'_, ListAction> {
    let spec = |i: usize| ItemSpec {
        key: i as u64,
        revision: 1,
        class: EstimateClass(0),
        gap: 0.0,
        shown: true,
        navigable: true,
    };
    scroll_list(state)
        .virtualised(true)
        .items(
            1,
            1000,
            spec,
            |_| Estimate::Fixed {
                ems: LINE_ESTIMATE / 15.0,
            },
            |i| ListChild::new(TextStyle::Interface.text(format!("Line {i}"))),
        )
        .on_action(|action| action)
        .into()
}

/// One frame of the list in a window: laid out, redrawn, and what it
/// reports of its scrolling given back to its state.
fn show(state: &mut ListState<u64>, cache: &mut Cache, renderer: &mut Renderer) {
    let mut messages = Vec::new();
    {
        let root = widget::container(lines(state))
            .width(Length::Fill)
            .height(Length::Fill);
        let mut ui = UserInterface::build(
            root,
            Size::new(600.0, 500.0),
            std::mem::take(cache),
            renderer,
        );
        let _ = ui.update(
            &[cosmic::iced::Event::Window(
                cosmic::iced::window::Event::RedrawRequested(std::time::Instant::now()),
            )],
            mouse::Cursor::Available(Point::new(10.0, 10.0)),
            renderer,
            &mut Board,
            &mut messages,
        );
        *cache = ui.into_cache();
    }
    for message in messages {
        if let ListAction::Scrolled(viewport) = message {
            drop(state.apply::<()>(ListAction::Scrolled(viewport)));
        }
    }
}

#[test]
fn a_width_and_a_lists_extents_do_not_outlast_a_font_that_is_loaded() {
    // The renderer pins the toolkit's fonts; then the font system is given
    // the bold face of the interface font and nothing else of it, before
    // anything is measured.
    let mut renderer = test_fonts::renderer().expect("headless tiny-skia renderer");
    {
        let mut db = cosmic_text::fontdb::Database::new();
        db.load_font_data(include_bytes!("../test-fonts/OpenSans-Bold.ttf").to_vec());
        db.set_sans_serif_family("Open Sans");
        let mut system = font_system().write().expect("the font system");
        *system.raw() = cosmic_text::FontSystem::new_with_locale_and_db("en-US".into(), db);
    }

    // A length in characters is so many of the style's "0", a width the
    // type scale measures and keeps.
    let in_bold = Extent::characters(10).pixels();
    assert_eq!(Extent::characters(10).pixels(), in_bold);

    // A list: item 0 is laid out, then item 700 is brought into view and
    // item 0, out of view, keeps the extent it was laid out with.
    let mut state = ListState::new();
    let mut cache = Cache::default();
    let high = |state: &ListState<u64>, key: u64| {
        state.start_of(key + 1).expect("an item") - state.start_of(key).expect("an item")
    };
    show(&mut state, &mut cache, &mut renderer);
    drop(
        state
            .reveal::<()>(700, Reveal::Start { margin: 0.0 })
            .expect("item 700 is in the list"),
    );
    show(&mut state, &mut cache, &mut renderer);
    show(&mut state, &mut cache, &mut renderer);
    let measured = state.measured_keys();
    assert!(measured.contains(&0) && measured.contains(&700));
    assert_eq!(high(&state, 0), TextStyle::Interface.line());

    // The regular face arrives.
    font_system().write().expect("the font system").load_font(
        include_bytes!("../test-fonts/OpenSans-Regular.ttf")
            .as_slice()
            .into(),
    );

    // Measured again, in the face that arrived: a "0" is not quite as wide
    // in the regular face as in the bold.
    let in_regular = Extent::characters(10).pixels();
    assert_ne!(in_regular, in_bold);

    show(&mut state, &mut cache, &mut renderer);
    let measured = state.measured_keys();
    assert!(measured.contains(&700), "in view, it is laid out again");
    assert!(
        !measured.contains(&0),
        "out of view, its extent under the old fonts is forgotten"
    );
    assert_eq!(high(&state, 0), LINE_ESTIMATE, "and it is the estimate");
}
