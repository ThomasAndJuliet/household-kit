// SPDX-License-Identifier: GPL-3.0-only

//! A size kept for a component does not outlast a change of the desktop's
//! Density.
//!
//! The kit takes no space from the theme, but a component of an
//! application's may hold a widget of the toolkit's, which takes the
//! theme's spacing steps inside itself. The person changes Density while
//! the application runs: the component's value is what it was, and its
//! size is another.
//!
//! This is a file of its own, and so a process of its own, because the
//! toolkit's theme is one for a process.

// The process has one pin of the test fonts. With the feature `spec` the
// library has it, and pins where a style is asked for a font; without the
// feature the library has none, and this file's copy is the one.
#[cfg(not(feature = "spec"))]
#[path = "../src/test_fonts.rs"]
mod test_fonts;
#[cfg(feature = "spec")]
use household_widgets::spec as test_fonts;

use cosmic::iced::Size;
use cosmic::theme::ThemeType;
use cosmic::{Element, widget};
use household_widgets::view::{IntoPart, Kind, Leaf, Level, Part, Value, column, stages};
use std::sync::Arc;

/// Two boxes 50 wide in the toolkit's settings row, which puts its own
/// step (`space_xs`) between them.
#[derive(Value)]
struct ToolkitRow;

impl<'a> Leaf<'a, ()> for ToolkitRow {
    fn view(&self, _: Level) -> Element<'a, ()> {
        let part = || widget::Space::new().width(50).height(20).into();
        widget::settings::item_row(vec![part(), part()])
            .width(cosmic::iced::Length::Shrink)
            .into()
    }
}

/// The toolkit's theme in force, with `step` for its `space_xs`.
#[expect(
    clippy::disallowed_fields,
    reason = "the desktop's setting changes: what the test is of"
)]
fn set_step(step: u16) {
    let mut theme = cosmic::Theme::dark().cosmic().clone();
    theme.spacing.space_xs = step;
    cosmic::theme::set_active(ThemeType::Custom(Arc::new(theme)));
}

#[test]
fn a_kept_size_does_not_outlast_the_toolkits_spacing() {
    let renderer = test_fonts::renderer().expect("the software renderer");
    let width = || {
        let view = stages(
            Vec::<Part<'static, ()>>::new(),
            column(Kind::GroupSeparate, [ToolkitRow.named("row")]),
        );
        let parts = view.shown(&renderer, Size::new(400.0, 200.0)).parts();
        let found = parts.iter().find(|part| part.path == "row");
        found.expect("the row is shown").bounds.width
    };
    for step in [12, 8, 16, 12] {
        set_step(step);
        assert_eq!(width(), 100.0 + f32::from(step), "with a step of {step}");
        assert_eq!(width(), 100.0 + f32::from(step), "and again");
    }
}
