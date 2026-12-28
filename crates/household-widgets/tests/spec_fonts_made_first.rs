// SPDX-License-Identifier: GPL-3.0-only

//! With the feature `spec`, a text made from a style before anything is
//! laid out is already in the test fonts.
//!
//! A text carries the name of its font from the moment it is made. If the
//! test fonts were put in place only when a layout pass opens, a text made
//! before the first pass would carry the name of the desktop's interface
//! font, which the test fonts then replace: it would be set in whatever the
//! font system falls back to. So the fonts are pinned where a font is asked
//! for (`text_style::interface_font`, `monospace_font`), which making a
//! text does.
//!
//! This is a file of its own, and so a process of its own, because it is
//! about the first text of a process. Nothing else may be added to it.
//!
//! It cannot fail on a machine whose desktop interface font is an installed
//! Open Sans: the text is then the same width pinned or not.

#![cfg(feature = "spec")]

use cosmic::iced::advanced::Widget;
use cosmic::iced::advanced::layout::Limits;
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::{Font, Pixels, Size};
use cosmic::{Element, Renderer, Theme};
use household_widgets::spec;
use household_widgets::view::TextStyle;

const WORDS: &str = "Show the reading column beside the conversation";

fn wide(mut text: Element<'_, ()>, renderer: &Renderer) -> f32 {
    let widget: &mut dyn Widget<(), Theme, Renderer> = text.as_widget_mut();
    let mut tree = Tree::new(&*widget);
    widget
        .layout(
            &mut tree,
            renderer,
            &Limits::new(Size::ZERO, Size::new(2000.0, 400.0)),
        )
        .size()
        .width
}

#[test]
fn a_text_made_before_any_layout_is_in_the_test_fonts() {
    // Made first, before a renderer and before any layout.
    let made_first: Element<'_, ()> = TextStyle::Interface.text(WORDS).into();
    // A renderer of the test's own: nothing is pinned by making it. The
    // toolkit alone lays the text out; nothing of the kit's is asked.
    let own = cosmic::iced::futures::executor::block_on(<Renderer as Headless>::new(
        Font::default(),
        Pixels(14.0),
        Some("tiny-skia"),
    ))
    .expect("headless tiny-skia renderer");
    let first = wide(made_first, &own);

    let pinned = spec::renderer().expect("headless tiny-skia renderer");
    let in_test_fonts = wide(TextStyle::Interface.text(WORDS).into(), &pinned);
    assert_eq!(first, in_test_fonts);
}
