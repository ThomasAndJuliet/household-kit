// SPDX-License-Identifier: GPL-3.0-only

//! The search box as a part of a view (`view_search_box.rs`): its size, and
//! what a person does with it in a window.

use super::page_header_tests::stands_out;
use super::part_tests::{block, boxes_in, named};
use super::*;
use crate::ShortTextBox;
use crate::short_text_box::Action;
use crate::spacing::control_height;
use crate::text_style::tests::WithInterfaceSize;
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::{self, key};
use cosmic::iced::{Event, Point, Rectangle, Size, mouse};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

// It takes the width it is given, and beside what does not give way it is
// squeezed no further than its measure; a control high at every size.
#[test]
fn a_search_box_grows_and_comes_down_to_its_measure() {
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for typed in ["", "tides"] {
            let typed = kept(ShortTextBox::starting_with(typed));
            let least = measures::SEARCH.pixels();
            for (room, wide) in [(800.0, 800.0 - 112.0), (least + 112.0, least)] {
                let view = row(
                    Kind::GroupRelated,
                    [
                        SearchBox::new(typed, "Search", |_| ()).into(),
                        block(100.0, 10.0).named("beside"),
                    ],
                );
                let found = boxes_in(&view, room, 200.0);
                assert_eq!(
                    named(&found, "search").size(),
                    Size::new(wide, control_height()),
                    "{size:?} in {room}"
                );
            }
            // Under that it goes on to another line.
            let wrapped = wrap(
                Kind::GroupRelated,
                [
                    SearchBox::new(typed, "Search", |_| ()).named("box"),
                    block(100.0, 10.0).named("beside"),
                ],
            );
            let found = boxes_in(&wrapped, least + 100.0, 200.0);
            assert_eq!(named(&found, "box").width, least + 100.0);
            assert!(named(&found, "beside").y > control_height());
        }
    }
}

/// An application with one search box: what is typed in it, and what else
/// there is on its page.
#[derive(Clone)]
struct App {
    typed: Rc<RefCell<&'static ShortTextBox>>,
    before: Rc<RefCell<bool>>,
}

impl App {
    fn new(typed: &str) -> Self {
        Self {
            typed: Rc::new(RefCell::new(kept(ShortTextBox::starting_with(typed)))),
            before: Rc::new(RefCell::new(true)),
        }
    }

    /// The page: the box beside a block where there is room, and else over
    /// it; and before the box, now and then, another part.
    fn page(&self) -> impl Fn() -> Element<'static, Action> + use<> {
        let app = self.clone();
        move || {
            let typed: &'static ShortTextBox = *app.typed.borrow();
            let search = || SearchBox::new(typed, "Search", |action| action).into_part();
            let before = || (*app.before.borrow()).then(|| block(60.0, 20.0).into());
            let beside = || block(160.0, 20.0).into_part();
            stages(
                [row(
                    Kind::GroupRelated,
                    before().into_iter().chain([search(), beside()]),
                )],
                column(
                    Kind::GroupRelated,
                    before().into_iter().chain([beside(), search()]),
                ),
            )
            .into()
        }
    }

    /// Does what the box sent, as an application does.
    fn perform(&self, sent: Vec<Action>) {
        for action in sent {
            let mut now = ShortTextBox::starting_with(self.typed.borrow().value());
            now.perform(action);
            *self.typed.borrow_mut() = kept(now);
        }
    }

    fn value(&self) -> &'static str {
        self.typed.borrow().value()
    }
}

/// A box that lives as long as a mounted view's elements are asked to.
fn kept(typed: ShortTextBox) -> &'static ShortTextBox {
    Box::leak(Box::new(typed))
}

/// The key that types `letter`.
fn letter(letter: &'static str) -> Event {
    let key = keyboard::Key::Character(letter.into());
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        modifiers: keyboard::Modifiers::default(),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        text: Some(letter.into()),
        repeat: false,
    })
}

const WIDE: Size = Size::new(700.0, 200.0);
const NARROW: Size = Size::new(300.0, 200.0);

/// The focused box of `window`.
fn focus(window: &mut Mounted, app: &App) -> Option<Rectangle> {
    window.focused(&app.page())
}

// The page says nothing about what the box keeps. The person types in the
// middle of a word; a part before the box goes, the page goes on to another
// stage and comes back, and each letter lands where the caret was.
#[test]
fn what_is_being_typed_goes_on_whatever_changes_round_the_box() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let app = App::new("tide");
    let page = app.page();
    let mut window = Mounted::new(WIDE);
    window.frame(&page, Instant::now());
    window.press(&page, Point::new(400.0, 16.0), mouse::Button::Left);
    assert!(
        focus(&mut window, &app).is_some(),
        "a press gives it the focus"
    );
    // The caret is before the last letter
    window.key(&page, key::Named::ArrowLeft);
    app.perform(window.send(&page, &[letter("a")]));
    assert_eq!(app.value(), "tidae");
    *app.before.borrow_mut() = false;
    app.perform(window.send(&page, &[letter("b")]));
    assert_eq!(app.value(), "tidabe", "a part before it went");
    window.resize(NARROW);
    app.perform(window.send(&page, &[letter("c")]));
    assert_eq!(app.value(), "tidabce", "another stage");
    window.resize(WIDE);
    *app.before.borrow_mut() = true;
    app.perform(window.send(&page, &[letter("d")]));
    assert_eq!(app.value(), "tidabcde", "and back");
}

// The magnifier, the words and the clear button are seen on the box's own
// ground, and the box on the page's, in both themes.
#[test]
fn a_search_box_can_be_read_in_both_themes() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let typed = kept(ShortTextBox::starting_with("harbour"));
    let view = move || -> Element<'static, Action> {
        let search = SearchBox::new(typed, "Search", |action| action);
        stages(
            [] as [Part<'_, Action>; 0],
            column(Kind::RowList, [search.into()]),
        )
        .into()
    };
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        let is_dark = theme.theme_type.is_dark();
        let mut window = Mounted::new(NARROW).under(theme);
        let drawn = window.drawn(&view);
        let ground = drawn[(8 * NARROW.width as usize + 150) * 4];
        assert_eq!(ground < 128, is_dark, "the box is of its theme: {ground}");
        for (what, left, width) in [
            ("the magnifier", 8.0, 18.0),
            ("the words", 34.0, 60.0),
            ("the clear button", NARROW.width - 32.0, 20.0),
        ] {
            let area = Rectangle::new(Point::new(left, 8.0), Size::new(width, 16.0));
            let most = stands_out(&drawn, NARROW.width, area);
            assert!(most > 100, "{what}, dark {is_dark}: {most}");
        }
    }
}

// The clear button is there while there is something to clear. A press on it
// sends the edit that empties the box, which Undo takes back.
#[test]
fn the_clear_button_empties_the_box_and_undo_brings_it_back() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let clear = Point::new(NARROW.width - 24.0, 16.0);
    let press = |typed: &'static ShortTextBox| {
        let view = move || -> Element<'static, Action> {
            let search = SearchBox::new(typed, "Search", |action| action);
            stages(
                [] as [Part<'_, Action>; 0],
                column(Kind::RowList, [search.into()]),
            )
            .into()
        };
        let mut window = Mounted::new(NARROW);
        window.frame(&view, Instant::now());
        window.press(&view, clear, mouse::Button::Left)
    };
    assert_eq!(press(kept(ShortTextBox::new())), Vec::<Action>::new());

    let mut typed: ShortTextBox = ShortTextBox::starting_with("harbour");
    let sent = press(kept(ShortTextBox::starting_with("harbour")));
    assert_eq!(sent.len(), 1, "{sent:?}");
    for action in sent {
        typed.perform(action);
    }
    assert_eq!(typed.value(), "");
    typed.perform(Action::Undo);
    assert_eq!(typed.value(), "harbour");
}
