// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::test_renderer::renderer;
use crate::text_style::TextStyle;
use cosmic::iced::advanced::layout::{Limits, Node};
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::{Length, Size};
use cosmic::widget;

/// A label and, `gap` under it, a description that wraps onto several
/// lines, as wide as they are given
fn label_and_description(description: &str, gap: f32) -> Element<'static, ()> {
    widget::column::with_children(vec![
        TextStyle::Interface.text("Wrap long lines").into(),
        TextStyle::Caption.text(description.to_owned()).into(),
    ])
    .spacing(gap)
    .width(Length::Fill)
    .into()
}

/// A row of `text` and a control `control` high at its end, in a room 300
/// wide, as the toolkit's row lays it out and as [`Level`] does
fn laid_out(text: Element<'static, ()>, control: f32, levelled: bool) -> Node {
    let row: Element<'_, ()> = widget::row::with_children(vec![
        text,
        widget::Space::new().width(40).height(control).into(),
    ])
    .into();
    let mut row: Element<'_, ()> = if levelled {
        Level::new(row).into()
    } else {
        row
    };
    let renderer = renderer();
    let mut tree = Tree::new(row.as_widget());
    row.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(300.0, 400.0)),
    )
}

/// A row of a label over a description that wraps onto several lines, and
/// a control `control` high at its end, in a room 300 wide; where the
/// control is put, from the row's top
fn control_at(description: &str, control: f32) -> f32 {
    laid_out(label_and_description(description, 2.0), control, true).children()[1]
        .bounds()
        .y
}

const LONG: &str = "Lines that are longer than the window is wide are continued on the next \
                    line, and the line after that, for as long as it takes to show them whole";

/// The first lines are the module's: a label's line is the Interface line
/// and a description's the Caption line, at the interface size in force
#[test]
fn the_first_lines_are_the_styles_lines() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let (label, caption) = (TextStyle::Interface.line(), TextStyle::Caption.line());
        // A label of one line and a long description: one line of each
        assert_eq!(
            first_lines(2, label, 2.0, Some(5.0 * caption)),
            label + 2.0 + caption,
            "{size:?}"
        );
        // A short description is all there is of it
        assert_eq!(first_lines(2, label, 2.0, Some(0.0)), label + 2.0);
        // A label of two lines fills the cap; one of three is cut to it
        assert_eq!(first_lines(2, 2.0 * label, 2.0, Some(caption)), 2.0 * label);
        assert_eq!(first_lines(2, 3.0 * label, 0.0, None), 2.0 * label);
        assert_eq!(first_lines(2, label, 0.0, None), label);
    }
}

/// A control is centred on the row's first two lines, a label's and one
/// of its description's, however far the description runs on, at every
/// interface size; a control taller than those lines starts at the top
#[test]
fn a_control_is_centred_on_the_first_two_lines_at_every_interface_size() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let band = TextStyle::Interface.line() + 2.0 + TextStyle::Caption.line();
        assert_eq!(control_at(LONG, 26.0), (band - 26.0) / 2.0, "{size:?}");
        assert_eq!(control_at(LONG, 60.0), 0.0, "{size:?}");
    }
}

/// Which child is the text: the one before the control, or the first
#[test]
fn the_control_is_centred_on_the_text_it_is_told_of() {
    let renderer = renderer();
    let block = |height: f32| {
        Element::<'_, ()>::from(
            cosmic::iced::widget::Space::new()
                .width(10.0)
                .height(height),
        )
    };
    // Each lower than one line, so the control's middle is the text's
    let control_under = |children: &[f32], text_first: bool| {
        let row = cosmic::iced::widget::Row::with_children(children.iter().map(|&h| block(h)));
        let mut level = Level::new(row);
        if text_first {
            level = level.text_first();
        }
        let mut level: Element<'_, ()> = level.into();
        let mut tree = Tree::new(level.as_widget());
        let limits = Limits::new(Size::ZERO, Size::new(200.0, 200.0));
        let node = level.as_widget_mut().layout(&mut tree, &renderer, &limits);
        node.children().last().map(|control| control.bounds().y)
    };
    assert_eq!(control_under(&[8.0, 14.0, 4.0], false), Some(5.0));
    assert_eq!(control_under(&[8.0, 14.0, 4.0], true), Some(2.0));
    assert_eq!(control_under(&[8.0, 4.0], false), Some(2.0));
    assert_eq!(control_under(&[8.0, 4.0], true), Some(2.0));
    // Nothing beside a text, or no child: as the row has it
    assert_eq!(control_under(&[4.0], false), Some(0.0));
    assert_eq!(control_under(&[], true), None);
}

/// `Level` moves the control down the row and changes nothing else: the
/// row is the size the toolkit's row has, with a control lower than the
/// first lines and with one taller than they are, which must not make the
/// row ask for more, and the control is as far across as it was
#[test]
fn the_row_keeps_its_size_and_the_control_its_place_across() {
    for control in [26.0, 60.0] {
        let plain = laid_out(label_and_description(LONG, 2.0), control, false);
        let levelled = laid_out(label_and_description(LONG, 2.0), control, true);
        assert_eq!(levelled.size(), plain.size(), "{control}");
        let (was, is) = (
            plain.children()[1].bounds(),
            levelled.children()[1].bounds(),
        );
        assert_eq!((is.x, is.size()), (was.x, was.size()), "{control}");
        assert_eq!(
            levelled.children()[0].bounds(),
            plain.children()[0].bounds(),
            "{control}"
        );
    }
    // And it does move the lower control: the toolkit's row has it at
    // the top
    let plain = laid_out(label_and_description(LONG, 2.0), 26.0, false);
    assert_eq!(plain.children()[1].bounds().y, 0.0);
    assert!(control_at(LONG, 26.0) > 0.0);
}

/// The label and its description are found through what an application
/// puts round them, for as long as that is one child that starts at its
/// holder's top and is as high as its holder: a container that pads them
/// at the sides, and one in another. A container that pads them above is
/// where the search stops: the text is then one block, and the control is
/// centred on its first two lines as on a label's. The description is 8
/// under the label here: with the 2 of a settings row a label's line, the
/// gap and a description's line are as high as two of a label's lines at
/// every interface size, and the two cases could not be told apart
#[test]
fn the_text_is_found_through_a_single_child_that_is_as_high_as_its_holder() {
    let text = || label_and_description(LONG, 8.0);
    let control_beside =
        |text: Element<'static, ()>| laid_out(text, 26.0, true).children()[1].bounds().y;
    let at_the_sides = || -> Element<'static, ()> {
        widget::container(text())
            .padding([0, 12])
            .width(Length::Fill)
            .into()
    };
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let label = TextStyle::Interface.line();
        let found = (label + 8.0 + TextStyle::Caption.line() - 26.0) / 2.0;
        assert_eq!(control_beside(text()), found, "{size:?}");
        assert_eq!(control_beside(at_the_sides()), found, "{size:?}");
        let in_another: Element<'static, ()> =
            widget::container(at_the_sides()).width(Length::Fill).into();
        assert_eq!(control_beside(in_another), found, "{size:?}");

        let above: Element<'static, ()> = widget::container(text())
            .padding([4, 0])
            .width(Length::Fill)
            .into();
        let block = (2.0 * label - 26.0) / 2.0;
        assert_eq!(control_beside(above), block, "{size:?}");
        assert_ne!(block, found, "{size:?}");
    }
}
