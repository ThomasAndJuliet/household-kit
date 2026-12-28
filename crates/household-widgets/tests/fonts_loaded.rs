// SPDX-License-Identifier: GPL-3.0-only

//! A size kept for a leaf does not outlast a font that is loaded.
//!
//! A font that arrives late changes the shape of text that fell back to
//! another font until then, so the version of the font system, which
//! counts the fonts loaded, is part of what a kept size depends on
//! (the kit's `text_style::in_force`).
//!
//! This is a file of its own, and so a process of its own, because the
//! font system is one for a process: loading a font here, among the
//! crate's own tests, would drop the sizes kept by every test running
//! beside it. Nothing else may be added to this file.

// The process has one pin of the test fonts. With the feature `spec` the
// library has it, and pins where a style is asked for a font; without the
// feature the library has none, and this file's copy is the one.
#[cfg(not(feature = "spec"))]
#[path = "../src/test_fonts.rs"]
mod test_fonts;
#[cfg(feature = "spec")]
use household_widgets::spec as test_fonts;

use cosmic::iced::Size;
use cosmic::iced::advanced::Widget;
use cosmic::iced::advanced::graphics::text::font_system;
use cosmic::iced::advanced::layout::Limits;
use cosmic::iced::advanced::widget::Tree;
use cosmic::{Element, Renderer, Theme};
use household_widgets::view::{Label, Leaf, Level, Part, leaf, stages};
use std::cell::Cell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A leaf whose builds are counted. The count is not part of its value.
struct Counted<L>(L, Rc<Cell<usize>>);

impl<L: Hash> Hash for Counted<L> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<'a, L: Leaf<'a, ()>> Leaf<'a, ()> for Counted<L> {
    fn view(&self, form: Level) -> Element<'a, ()> {
        self.1.set(self.1.get() + 1);
        self.0.view(form)
    }
}

/// How many times a label is built when a view of it is laid out.
fn built(renderer: &Renderer) -> usize {
    let count = Rc::new(Cell::new(0));
    let label = leaf(Counted(
        Label::new("Reading column").description("How wide the text of a conversation is."),
        count.clone(),
    ));
    let mut element: Element<'_, ()> = stages(Vec::<Part<'_, ()>>::new(), label).into();
    let widget: &mut dyn Widget<(), Theme, Renderer> = element.as_widget_mut();
    let mut tree = Tree::new(&*widget);
    widget.layout(
        &mut tree,
        renderer,
        &Limits::new(Size::ZERO, Size::new(300.0, 4000.0)),
    );
    count.get()
}

#[test]
fn a_kept_answer_does_not_outlast_a_font_that_is_loaded() {
    let renderer = test_fonts::renderer().expect("headless tiny-skia renderer");
    // Nothing kept, then kept: the second layout builds the label less.
    let first = built(&renderer);
    let kept = built(&renderer);
    assert!(kept < first, "{kept} {first}");
    assert_eq!(built(&renderer), kept);
    // A font is loaded: the sizes kept are dropped, and the label is
    // built as it was the first time; then they are kept again.
    font_system().write().expect("the font system").load_font(
        include_bytes!("../test-fonts/OpenSans-Bold.ttf")
            .as_slice()
            .into(),
    );
    assert_eq!(built(&renderer), first);
    assert_eq!(built(&renderer), kept);
}
