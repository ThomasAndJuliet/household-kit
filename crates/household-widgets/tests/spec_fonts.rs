// SPDX-License-Identifier: GPL-3.0-only

//! With the feature `spec`, the first thing laid out in a process is laid
//! out in the test fonts, whoever made the renderer.
//!
//! An application's test may make a renderer of its own and not
//! `spec::renderer`. The test fonts replace the font system of the process,
//! so they must be in place before anything is measured: a view measured
//! partly before and partly after is planned in one font and shown in
//! another. What text is set in is asked when a layout pass opens, before
//! anything is measured (`text_style::in_force`), and that asks for the
//! fonts, which pins them (`text_style::interface_font`).
//!
//! This is a file of its own, and so a process of its own, because it is
//! about the first layout of a process. Nothing else may be added to it.
//!
//! It cannot fail on a machine whose desktop interface font is an installed
//! Open Sans: the label is then the same width pinned or not.

#![cfg(feature = "spec")]

use cosmic::iced::advanced::Widget;
use cosmic::iced::advanced::layout::Limits;
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::{Font, Pixels, Size};
use cosmic::{Element, Renderer, Theme};
use household_widgets::spec;
use household_widgets::view::{IntoPart, Label, Part, TextStyle, stages};

const WORDS: &str = "Show the reading column beside the conversation";

#[test]
fn the_first_layout_of_a_process_is_in_the_test_fonts() {
    // A renderer of the test's own: nothing is pinned by making it.
    let own = cosmic::iced::futures::executor::block_on(<Renderer as Headless>::new(
        Font::default(),
        Pixels(14.0),
        Some("tiny-skia"),
    ))
    .expect("headless tiny-skia renderer");
    let view = stages(
        Vec::<Part<'_, ()>>::new(),
        Label::new(WORDS).one_line().named("label"),
    );
    let first = view
        .shown(&own, Size::new(2000.0, 400.0))
        .boxes()
        .into_iter()
        .find(|(path, _)| path == "label")
        .expect("the label is shown")
        .1
        .width;

    // The same words as a plain text of the toolkit's, laid out with the
    // pinned renderer: as wide as they are in the test fonts.
    let pinned = spec::renderer().expect("headless tiny-skia renderer");
    let mut text: Element<'_, ()> = TextStyle::Interface.text(WORDS).into();
    let widget: &mut dyn Widget<(), Theme, Renderer> = text.as_widget_mut();
    let mut tree = Tree::new(&*widget);
    let in_test_fonts = widget
        .layout(
            &mut tree,
            &pinned,
            &Limits::new(Size::ZERO, Size::new(2000.0, 400.0)),
        )
        .size()
        .width;
    assert_eq!(first, in_test_fonts);
}
