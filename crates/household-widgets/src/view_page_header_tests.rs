// SPDX-License-Identifier: GPL-3.0-only

//! The header of a page (`view_page_header.rs`): its height, its parts, and
//! the way back in a window.

use super::part_tests::{boxes_in, named};
use super::*;
use crate::spacing::control_height;
use crate::text_style::tests::WithInterfaceSize;
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Point, Rectangle, Size, mouse};
use std::time::Instant;

// A control and the header's inset high, at every interface size, with a way
// back and without; as wide as it is given. The title is in the middle of the
// height, after the button or at the header's side.
#[test]
fn a_header_is_one_height_with_a_way_back_and_without() {
    for (size, height) in [
        (InterfaceSize::Fourteen, 56.0),
        (InterfaceSize::Sixteen, 58.0),
        (InterfaceSize::Eighteen, 60.0),
    ] {
        let _size = WithInterfaceSize::set(size);
        for back in [false, true] {
            let header = PageHeader::new("Harbour lights");
            let header = if back {
                header.back((), "Back")
            } else {
                header
            };
            let page = column(Kind::GroupSeparate, [header.named("header")]);
            let found = boxes_in(&page, 500.0, 200.0);
            let whole = named(&found, "header");
            assert_eq!(whole.size(), Size::new(500.0, height), "{size:?} {back}");
            let title = named(&found, "header/words");
            assert_eq!(title.height, TextStyle::PageTitle.line());
            assert_eq!(title.center_y(), whole.center_y());
            let start = if back {
                let button = named(&found, "header/back");
                // Its picture begins where the title of a header without it does
                assert_eq!(button.position(), Point::new(12.0 - 8.0, 12.0));
                assert_eq!(button.size(), Size::new(control_height(), control_height()));
                button.x + button.width
            } else {
                assert!(found.iter().all(|(path, _)| path != "header/back"));
                12.0
            };
            assert_eq!(title.x, start);
            assert_eq!(title.x + title.width, 500.0 - 12.0);
        }
    }
}

/// The most that a channel of a pixel in `area` differs from the pixel at the
/// area's top left corner, in a window `wide` drawn as `drawn`: what is drawn
/// there, against what it is drawn on.
pub(super) fn stands_out(drawn: &[u8], wide: f32, area: Rectangle) -> u8 {
    let pixel = |x: usize, y: usize| &drawn[(y * wide as usize + x) * 4..][..3];
    let (left, top) = (area.x as usize, area.y as usize);
    let ground = pixel(left, top);
    let rows = top..(area.y + area.height) as usize;
    rows.flat_map(|y| (left..(area.x + area.width) as usize).map(move |x| pixel(x, y)))
        .flat_map(|pixel| pixel.iter().zip(ground).map(|(is, on)| is.abs_diff(*on)))
        .max()
        .expect("the area has a pixel")
}

// The arrow and the title are the window's text colour on its ground, in the
// light theme dark on light and in the dark theme the other way.
#[test]
fn a_header_can_be_read_in_both_themes() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let view = || -> Element<'static, u8> {
        let header = PageHeader::new("Harbour lights").back(7, "Back");
        stages(Vec::<Part<'static, u8>>::new(), header.into_part()).into()
    };
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        let cosmic = theme.cosmic();
        let (ground, ink) = (cosmic.bg_color().red, cosmic.on_bg_color().red);
        let least = ((ground - ink).abs() * 255.0 * 0.8) as u8;
        assert!(least > 100, "{ground} {ink}");
        let mut window = Mounted::new(Size::new(500.0, 200.0)).under(theme);
        let drawn = window.drawn(&view);
        for (left, width) in [(16.0, 24.0), (52.0, 100.0)] {
            let area = Rectangle::new(Point::new(left, 16.0), Size::new(width, 24.0));
            let most = stands_out(&drawn, 500.0, area);
            assert!(most >= least, "{area:?}: {most} of {least}");
        }
    }
}

// A press on the button goes back, and so does Enter while it has the focus;
// its tip says what it does. A press on the title does nothing.
#[test]
fn the_way_back_is_a_button_with_its_name_in_its_tip() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let view = || -> Element<'static, u8> {
        let header = PageHeader::new("Harbour lights").back(7, "Back");
        stages(Vec::<Part<'static, u8>>::new(), header.into_part()).into()
    };
    let (button, title) = (Point::new(28.0, 28.0), Point::new(80.0, 28.0));
    let mut window = Mounted::new(Size::new(500.0, 200.0));
    window.frame(&view, Instant::now());
    assert_eq!(
        window.press(&view, title, mouse::Button::Left),
        Vec::<u8>::new()
    );
    assert_eq!(window.press(&view, button, mouse::Button::Left), [7]);
    let square = Size::new(control_height(), control_height());
    let whole = Rectangle::new(Point::new(4.0, 12.0), square);
    assert_eq!(window.focus_at(&view, whole), Some(whole));
    assert_eq!(window.key(&view, Named::Enter), [7]);
    for (at, says) in [(title, false), (button, true)] {
        window.point(&view, at);
        window.wait(&view);
        assert_eq!(window.informing().is_some(), says, "{at:?}");
    }
}
