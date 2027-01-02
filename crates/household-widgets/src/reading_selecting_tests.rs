// SPDX-License-Identifier: GPL-3.0-only

//! What a person meets who selects what is read, in a window that is mounted as an
//! application mounts one.

use super::*;
use crate::short_text_box::ShortTextBox;
use crate::view::{
    ActionButton, ColumnWidth, Group, IntoPart, Kind, ListRow, Measure, Menu, MenuItem, Part,
    RowSelect, Rows, TextEntry, TextStyle, column, row, scroller, stages,
};
use crate::window::fixture::{Mounted, key_down, typing};
use cosmic::Element;
use cosmic::iced::keyboard::Modifiers;
use cosmic::iced::keyboard::key::Named;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const TITLE: &str = "Harbour at night";
const PARAGRAPH: &str = "The lamps are lit at dusk.";
const ROW: &str = "Willow and elm";
const BUTTON: &str = "Light the lamps";

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Pressed,
    Typed,
    Chosen(RowSelect),
    Released,
    Scrolled,
    Passage(Option<crate::view::Passage>),
    /// A pop-up was left
    Left,
    Comment,
    /// Something is written in a pop-up
    Wrote(crate::short_text_box::Action),
    /// As that, in a box of several lines
    Lines(crate::text_box::Action),
}

type Parts = Vec<Part<'static, Sent>>;
type Trees = Group<'static, Sent>;

/// How wide the lists are
#[expect(
    clippy::disallowed_methods,
    reason = "the width of a list that is made here, for these tests"
)]
const WIDE: Measure = Measure::named("WIDE", 380.0);

/// A window and the page in it, which can change
struct App {
    window: Mounted,
    parts: Rc<RefCell<Box<dyn Fn() -> Parts>>>,
    sent: Vec<Sent>,
}

fn words(text: impl Into<std::borrow::Cow<'static, str>>) -> Part<'static, Sent> {
    crate::view::leaf(crate::view::Text::new(TextStyle::Interface, text))
}

fn a_page() -> Parts {
    thread_local! {
        static TYPED: &'static ShortTextBox =
            Box::leak(Box::new(ShortTextBox::starting_with("tide")));
    }
    let typed = TYPED.with(|typed| *typed);
    vec![
        crate::view::leaf(crate::view::Text::new(TextStyle::PageTitle, TITLE)),
        words(PARAGRAPH),
        ActionButton::secondary(BUTTON, Sent::Pressed).into(),
        ListRow::shows(ROW).selects(Sent::Chosen).into(),
        TextEntry::new(typed, |_| Sent::Typed).called("Name"),
    ]
}

impl App {
    fn new(parts: impl Fn() -> Parts + 'static) -> Self {
        let mut app = Self {
            window: Mounted::new(Size::new(400.0, 320.0)),
            parts: Rc::new(RefCell::new(Box::new(parts))),
            sent: Vec::new(),
        };
        app.window.hold_the_clock();
        app.send(&[]);
        app
    }

    fn shows(&mut self, parts: impl Fn() -> Parts + 'static) {
        *self.parts.borrow_mut() = Box::new(parts);
        let view = self.view();
        self.sent.extend(self.window.frame(&view, Instant::now()));
    }

    fn view(&self) -> impl Fn() -> Element<'static, Sent> + use<> {
        let parts = self.parts.clone();
        move || {
            let parts = (parts.borrow())();
            stages(
                [] as [Part<'_, Sent>; 0],
                column(Kind::GroupSeparate, parts),
            )
            .into()
        }
    }

    fn send(&mut self, events: &[Event]) {
        let view = self.view();
        self.sent.extend(self.window.send(&view, events));
    }

    fn through(&mut self, operation: &mut dyn Operation) {
        let view = self.view();
        self.window.operate(&view, operation);
    }

    /// The text that says this
    fn text(&mut self, says: &str) -> Seen {
        let seen = look(&mut |operation| self.through(operation)).seen;
        let all = |text: &Seen| (text.key.clone(), Wants::Words(0..usize::MAX));
        let wants: Vec<_> = seen.iter().map(all).collect();
        let said = ask(wants, &mut |operation| self.through(operation)).says;
        let key = said.into_iter().find_map(|(key, said)| match said {
            Says::Words { words, .. } if words == says => Some(key),
            _ => None,
        });
        let key = key.unwrap_or_else(|| panic!("no text says {says:?}"));
        seen.into_iter().find(|text| text.key == key).expect("seen")
    }

    /// Where the place `at` of the text of one line that says this is
    fn at(&mut self, says: &str, at: usize) -> Point {
        let text = self.text(says);
        let bounds = text.at.bounds();
        let (mut low, mut high) = (bounds.x, bounds.x + bounds.width);
        for _ in 0..12 {
            let middle = (low + high) / 2.0;
            let point = Point::new(middle, bounds.center_y());
            let through = &mut |operation: &mut dyn Operation| self.through(operation);
            let found = place(&text, point, Unit::Letter, through);
            match found.expect("it answers").0.start < at {
                true => low = middle,
                false => high = middle,
            }
        }
        Point::new(high, bounds.center_y())
    }

    /// The wheel is turned with the pointer `at` that place
    fn scroll(&mut self, at: Point, y: f32) {
        self.point(at);
        let delta = mouse::ScrollDelta::Pixels { x: 0.0, y };
        self.send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);
        let view = self.view();
        for _ in 0..3 {
            self.sent.extend(self.window.frame(&view, Instant::now()));
        }
    }

    fn point(&mut self, at: Point) {
        let view = self.view();
        self.sent.extend(self.window.point(&view, at));
    }

    fn down(&mut self, at: Point) {
        self.point(at);
        let pressed = mouse::Event::ButtonPressed(mouse::Button::Left);
        self.send(&[Event::Mouse(pressed)]);
    }

    fn up(&mut self) {
        let released = mouse::Event::ButtonReleased(mouse::Button::Left);
        self.send(&[Event::Mouse(released)]);
    }

    fn click(&mut self, at: Point) {
        self.down(at);
        self.up();
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.down(from);
        self.point(to);
        self.up();
    }

    fn hold(&mut self, modifiers: Modifiers) {
        let changed = keyboard::Event::ModifiersChanged(modifiers);
        self.send(&[Event::Keyboard(changed)]);
    }

    /// The key of `letter` goes down with Ctrl; what is on the clipboard after
    fn ctrl(&mut self, letter: char) -> Option<String> {
        let mut event = typing(letter);
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers, text, ..
        }) = &mut event
        {
            (*modifiers, *text) = (Modifiers::CTRL, None);
        }
        self.window.copied.0 = None;
        self.send(&[event]);
        self.window.copied.0.clone()
    }

    fn press(&mut self, at: Point, button: mouse::Button) {
        let view = self.view();
        self.sent.extend(self.window.press(&view, at, button));
    }

    /// Chooses the row `label` of the menu that is open
    fn choose(&mut self, label: &str) -> Option<String> {
        self.window.copied.0 = None;
        let row = self.window.menu_row(label)?;
        self.press(row.center(), mouse::Button::Left);
        self.window.copied.0.clone()
    }

    /// The text box has the keyboard, as after a press in it
    fn in_the_box(&mut self) -> Option<Rectangle> {
        let view = self.view();
        let look = look(&mut |operation| self.through(operation));
        let low = look.seen.iter().map(|text| text.at.bounds());
        let low = low.map(|it| it.y + it.height).fold(0.0, f32::max);
        self.click(Point::new(200.0, low + 36.0));
        let focused = self.window.focused(&view);
        assert!(focused.is_some(), "the box has the keyboard");
        focused
    }

    fn selected(&self) -> Option<String> {
        self.window.selected()
    }

    fn drawn(&mut self) -> Vec<u8> {
        let view = self.view();
        self.window.drawn(&view)
    }
}

#[test]
fn a_drag_selects_from_letter_to_letter_either_way() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    app.drag(to, from);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    // Let go, it stays where it is
    app.point(Point::new(1.0, 1.0));
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    // A title as well, and then that alone is selected
    let (from, to) = (app.at(TITLE, 0), app.at(TITLE, 7));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("Harbour"));
    assert_eq!(app.sent, []);
}

#[test]
fn two_clicks_take_a_word_three_the_text_and_shift_goes_on_from_there() {
    let mut app = App::new(a_page);
    let in_lamps = app.at(PARAGRAPH, 6);
    app.click(in_lamps);
    assert_eq!(app.selected(), None);
    app.click(in_lamps);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    app.click(in_lamps);
    assert_eq!(app.selected().as_deref(), Some(PARAGRAPH));
    let (lamps, lit) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 17));
    app.click(Point::new(lamps.x, lamps.y));
    app.hold(Modifiers::SHIFT);
    app.click(lit);
    assert_eq!(app.selected().as_deref(), Some("lamps are lit"));
}

// A press goes on from the one before only soon after it and near it, as the toolkit has it.
#[test]
fn a_press_soon_after_another_at_its_place_takes_more() {
    let (at, when) = (Point::new(20.0, 30.0), Instant::now());
    let soon = when + Duration::from_millis(300);
    let first = Press::after(None, at, when);
    assert_eq!(first.unit, Unit::Letter);
    let units = std::iter::successors(Some(first), |it| Some(Press::after(Some(*it), at, when)));
    let units: Vec<_> = units.take(5).map(|press| press.unit).collect();
    let (word, whole) = (Unit::Word, Unit::Whole);
    assert_eq!(units, [Unit::Letter, word, whole, word, whole]);
    assert_eq!(Press::after(Some(first), at, soon).unit, word);
    let late = soon + Duration::from_millis(1);
    assert_eq!(Press::after(Some(first), at, late).unit, Unit::Letter);
    let beside = at + Vector::new(6.0, 0.0);
    assert_eq!(Press::after(Some(first), beside, when).unit, Unit::Letter);
}

// Without a selection a text takes nothing for itself that it did not before, and what
// is pressed is no text that is read.
#[test]
fn what_is_pressed_is_not_selected() {
    let mut app = App::new(a_page);
    let look = look(&mut |operation| app.through(operation));
    let button = look.over.first().expect("the button").at.bounds();
    let (left, right) = (
        Point::new(button.x + 20.0, button.center_y()),
        Point::new(button.x + button.width - 20.0, button.center_y()),
    );
    app.drag(left, right);
    assert_eq!(app.selected(), None);
    assert_eq!(app.sent, [Sent::Pressed]);
}

#[test]
fn shift_and_ctrl_choose_a_row_whose_words_a_drag_selects() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(ROW, 0), app.at(ROW, 6));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("Willow"));
    assert_eq!(app.sent, []);
    app.hold(Modifiers::CTRL);
    app.click(to);
    app.hold(Modifiers::SHIFT);
    app.click(to);
    let chosen = [RowSelect::Toggle, RowSelect::Range].map(Sent::Chosen);
    assert_eq!(app.sent, chosen);
    assert_eq!(app.selected().as_deref(), Some("Willow"));
}

#[test]
fn a_text_box_keeps_the_keyboard_while_something_is_selected() {
    let mut app = App::new(a_page);
    let view = app.view();
    let focused = app.in_the_box();
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    assert_eq!(app.window.focused(&view), focused);
    app.sent.clear();
    app.send(&[typing('s')]);
    assert_eq!(app.sent, [Sent::Typed]);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    // Beside the letters a press is what it was
    app.click(Point::new(390.0, from.y));
    assert_eq!(app.window.focused(&view), None);
}

#[test]
fn it_goes_with_a_press_on_what_is_read_and_with_escape() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    let title = app.at(TITLE, 3);
    app.click(title);
    assert_eq!(app.selected(), None);
    app.drag(from, to);
    let view = app.view();
    assert!(!app.window.leaves(&view, key_down(Named::Escape)));
    assert_eq!(app.selected(), None);
    assert!(app.window.leaves(&view, key_down(Named::Escape)));
}

#[test]
fn a_text_that_grows_at_its_end_keeps_it_and_one_that_changes_before_does_not() {
    let mut app = App::new(|| vec![words("The tide comes")]);
    let (from, to) = (app.at("The tide comes", 4), app.at("The tide comes", 8));
    app.drag(from, to);
    app.shows(|| vec![words("The tide comes in by night")]);
    assert_eq!(app.selected().as_deref(), Some("tide"));
    app.shows(|| vec![words("The ebb comes in by night")]);
    assert_eq!(app.selected(), None);
}

#[test]
fn ctrl_c_copies_what_is_selected_and_ctrl_a_takes_the_whole_text() {
    let mut app = App::new(a_page);
    assert_eq!(app.ctrl('c'), None);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    assert_eq!(app.ctrl('c').as_deref(), Some("lamps"));
    app.click(from);
    app.ctrl('a');
    assert_eq!(app.ctrl('c').as_deref(), Some(PARAGRAPH));
}

// Ctrl+A is for a text only while the press on it is the last that was done, and only
// where that selects something. Else the box that has the keyboard has it.
#[test]
fn ctrl_a_is_the_boxs_again_once_something_else_was_done() {
    let typed: fn(&mut App) = |app| app.send(&[typing('s')]);
    let gone: fn(&mut App) = |app| app.shows(|| a_page().into_iter().skip(2).collect());
    for (what, does) in [("typed", typed), ("gone", gone)] {
        let mut app = App::new(a_page);
        let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
        app.in_the_box();
        app.drag(from, to);
        does(&mut app);
        if what == "gone" {
            // The box stands elsewhere now and is another
            app.in_the_box();
        }
        app.ctrl('a');
        assert_eq!(app.ctrl('c').as_deref(), Some("tide"), "{what}");
    }
}

/// Takes every key, as a terminal does
#[derive(Clone, crate::view::Value)]
struct Terminal;

struct Takes;

impl<M> Widget<M, Theme, Renderer> for Takes {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(20.0), Length::Fixed(20.0))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(20.0, 20.0))
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if matches!(event, Event::Keyboard(keyboard::Event::KeyPressed { .. })) {
            shell.capture_event();
        }
    }
}

impl<'a, M: 'a> crate::view::Leaf<'a, M> for Terminal {
    fn view(&self, _: crate::view::Level) -> Element<'a, M> {
        Element::new(Takes)
    }
}

// Ctrl+C that somebody took was not for what is read: a terminal's is an interrupt, and a
// box that hides what it holds refuses to copy it.
#[test]
fn ctrl_c_that_somebody_took_copies_nothing() {
    let mut app = App::new(|| vec![words(PARAGRAPH), crate::view::leaf(Terminal)]);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert_eq!(app.ctrl('c'), None);

    let mut app = App::new(|| {
        thread_local! {
            static SECRET: &'static crate::PasswordBox = {
                let mut secret = crate::PasswordBox::new();
                secret.set("willow at low tide", crate::short_text_box::Caret::End);
                Box::leak(Box::new(secret))
            };
        }
        let secret = TextEntry::secret(SECRET.with(|it| *it), |_| Sent::Typed);
        vec![words(PARAGRAPH), secret.called("Phrase")]
    });
    app.in_the_box();
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert_eq!(app.ctrl('c'), None);
}

// What nobody sees selected is not copied: not a text that has gone, and not one that a
// dialog covers.
#[test]
fn what_is_not_shown_any_more_is_not_copied() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    app.shows(|| vec![words(TITLE)]);
    assert_eq!(app.selected(), None);
    assert_eq!(app.ctrl('c'), None);

    let is_open = Rc::new(std::cell::Cell::new(false));
    let mut app = App::new(a_page);
    let asked = is_open.clone();
    app.window = Mounted::new(Size::new(400.0, 320.0)).covered_by(move || {
        let button = ActionButton::secondary("Leave it", Sent::Pressed);
        let content = stages(
            [] as [Part<'_, Sent>; 0],
            column(Kind::GroupSeparate, [words("Put it out?"), button.into()]),
        );
        let layer = || {
            crate::window_layers::Layer::dialog(Id::new("ask"), content.into(), Id::new("leave"))
        };
        asked.get().then(layer)
    });
    app.send(&[]);
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    is_open.set(true);
    app.shows(a_page);
    assert_eq!(app.selected(), None);
}

/// A list of rows that are read, those of them whose number is not `without`
fn rows(
    state: &'static crate::view::ListState,
    without: Option<usize>,
    shape: fn(Trees) -> Trees,
) -> Parts {
    let numbers = (0..200).filter(|number| Some(*number) != without);
    let numbers: &'static imbl::Vector<usize> = Box::leak(Box::new(numbers.collect()));
    let group = shape(Group::new(Kind::GroupSeparate, "trees"));
    let group = group.rows(
        Rows::of(numbers, |number| format!("tree-{number}")),
        |number| words(format!("Tree number {number}")),
    );
    let list = crate::view::list(state, |_| Sent::Scrolled).groups([group]);
    let width = ColumnWidth::between(WIDE, WIDE);
    vec![list.in_one_column(width).grows().named("trees")]
}

fn a_list_state() -> &'static crate::view::ListState {
    Box::leak(Box::new(crate::view::ListState::new()))
}

// A row that is scrolled out of sight is not built, and is selected still. One that is not
// in the list any more is not.
#[test]
fn a_row_out_of_sight_is_selected_still_and_one_that_has_gone_is_not() {
    let state = a_list_state();
    let mut app = App::new(move || rows(state, None, |group| group));
    let (from, to) = (app.at("Tree number 3", 0), app.at("Tree number 3", 4));
    app.drag(from, to);
    app.scroll(from, -3_000.0);
    let look = look(&mut |operation| app.through(operation));
    assert!(look.seen.len() < 100, "{}", look.seen.len());
    let row = ask(
        look.seen
            .iter()
            .map(|it| (it.key.clone(), Wants::Words(0..99)))
            .collect::<Vec<_>>(),
        &mut |operation| app.through(operation),
    );
    let is_three =
        |says: &Says| matches!(says, Says::Words { words, .. } if words == "Tree number 3");
    assert!(!row.says.values().any(is_three), "it is not built");
    assert_eq!(app.selected().as_deref(), Some("Tree"));
    app.shows(move || rows(state, Some(50), |group| group));
    assert_eq!(app.selected().as_deref(), Some("Tree"));
    app.shows(move || rows(state, Some(3), |group| group));
    assert_eq!(app.selected(), None);
}

// A heading that stays in view covers the rows that go under it.
#[test]
fn a_heading_over_a_text_shields_it() {
    let state = a_list_state();
    let heading = |group: Trees| group.sticky_heading(words("Trees"));
    let mut app = App::new(move || rows(state, None, heading));
    let under = app.text("Tree number 0").at.bounds();
    app.scroll(under.center(), -1_500.0);
    let heading = app.text("Trees").at.bounds();
    assert!(heading.y < 20.0, "it stays: {heading:?}");
    // Over the whole height of the heading, where the letters of a row go through
    for step in 0..heading.height as usize {
        let y = heading.y + step as f32 + 0.5;
        app.drag(Point::new(70.0, y), Point::new(85.0, y));
        assert_eq!(app.selected(), None, "{y} of {heading:?}");
    }
    let (from, to) = (app.at("Trees", 0), app.at("Trees", 4));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("Tree"));
}

// Both halves of every letter are in its word.
#[test]
fn a_double_click_on_either_half_of_a_letter_takes_its_word() {
    for (letter, word) in [(4, "lamps"), (8, "lamps"), (22, "dusk"), (9, " ")] {
        for right in [false, true] {
            let mut app = App::new(a_page);
            // The place after a letter begins in the middle of it
            let middle = app.at(PARAGRAPH, letter + 1);
            let x = middle.x + if right { 1.0 } else { -1.0 };
            let at = Point::new(x, middle.y);
            app.click(at);
            app.click(at);
            assert_eq!(app.selected().as_deref(), Some(word), "{letter} {right}");
        }
    }
}

/// An application's own area for the pointer, round a text of the kit's
#[derive(Clone, crate::view::Value)]
struct Area;

impl<'a> crate::view::Leaf<'a, Sent> for Area {
    fn view(&self, level: crate::view::Level) -> Element<'a, Sent> {
        let text = crate::view::Text::new(TextStyle::Interface, PARAGRAPH);
        let text: Element<'a, Sent> = crate::view::Leaf::<Sent>::view(&text, level);
        let area = cosmic::widget::mouse_area(text);
        let area = area.on_press(Sent::Pressed).on_release(Sent::Released);
        area.on_right_press(Sent::Pressed).into()
    }
}

// A click that selects nothing is heard by what is round the letters, at its end. A drag
// and the further clicks of a double one are for the selection alone.
#[test]
fn a_click_that_selects_nothing_is_an_ordinary_click() {
    let mut app = App::new(|| vec![crate::view::leaf(Area)]);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    let on_it = app.at(PARAGRAPH, 6);
    app.down(on_it);
    assert_eq!(app.sent, []);
    app.up();
    assert_eq!(app.sent, [Sent::Pressed, Sent::Released]);
    app.sent.clear();
    app.click(on_it);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert!(!app.sent.contains(&Sent::Pressed), "{:?}", app.sent);
    app.sent.clear();
    app.click(Point::new(390.0, 310.0));
    app.sent.clear();
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert!(!app.sent.contains(&Sent::Pressed), "{:?}", app.sent);
}

// The keys go where a press beside the letters sends them, and a row takes a click on its
// words as one beside them.
#[test]
fn a_click_on_letters_moves_the_keys_as_one_beside_them() {
    let mut app = App::new(a_page);
    let view = app.view();
    assert!(app.in_the_box().is_some());
    let on_it = app.at(PARAGRAPH, 6);
    app.click(on_it);
    assert_eq!(app.window.focused(&view), None);

    let state = a_list_state();
    let list = move || {
        let group = Group::new(Kind::GroupSeparate, "trees").items(
            0..5,
            |number| format!("tree-{number}"),
            |number| {
                let light = ActionButton::secondary("Light", Sent::Pressed);
                row(
                    Kind::GroupRelated,
                    [words(format!("Tree number {number}")), light.into()],
                )
            },
        );
        let list = crate::view::list(state, |_| Sent::Scrolled).one_stop();
        let width = ColumnWidth::between(WIDE, WIDE);
        let list = list.groups([group]).in_one_column(width);
        vec![list.grows().named("trees")]
    };
    let mut app = App::new(list);
    let in_hand = |app: &mut App, at: Point| {
        app.click(at);
        state.reader_in_hand_for_tests()
    };
    let on_it = app.at("Tree number 3", 6);
    let other = app.at("Tree number 1", 6);
    let beside = Point::new(app.text("Tree number 3").at.bounds().x + 200.0, on_it.y);
    let wanted = in_hand(&mut app, beside);
    assert_eq!(wanted.as_deref(), Some("tree-3"));
    assert_ne!(in_hand(&mut app, other), wanted);
    assert_eq!(in_hand(&mut app, on_it), wanted);
}

/// A hand on `app`, whose [`Selecting`] is not the window's
fn hears(app: &mut App, it: &mut Selecting, event: &Event, at: Point, walks: &mut usize) -> bool {
    let (mut sent, held) = (Vec::<()>::new(), Modifiers::empty());
    let shell = &mut Shell::new(&mut sent);
    let texts = &mut |operation: &mut dyn Operation| {
        *walks += 1;
        app.through(operation);
    };
    it.hears(event, mouse::Cursor::Available(at), held, texts, shell)
}

fn all_lamps(lamps: usize) -> Parts {
    let lines = (0..lamps).map(|number| words(format!("Lamp number {number}")));
    vec![column(Kind::GroupSeparate, lines).read_together()]
}

// A pointer that moves takes one operation through the view.
#[test]
fn a_move_goes_through_the_view_once() {
    let mut app = App::new(|| all_lamps(8));
    let (from, to) = (app.at("Lamp number 1", 5), app.at("Lamp number 6", 4));
    let (mut it, mut walks) = (Selecting::default(), 0);
    let pressed = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    assert!(hears(&mut app, &mut it, &pressed, from, &mut walks));
    for step in 1..=10_u8 {
        let at = from + (to - from) * (f32::from(step) / 10.0);
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
        walks = 0;
        hears(&mut app, &mut it, &moved, at, &mut walks);
        assert_eq!(walks, 1, "{step}");
    }
    let selected = it.words().expect("a selection");
    assert!(
        selected.starts_with("number 1\nLamp number 2\n"),
        "{selected}"
    );
    assert!(selected.ends_with("\nLamp number 5\nLamp"), "{selected}");
}

// *Copy* is offered to the menu that the press opens, and to none that a key opens later.
#[test]
fn a_menu_that_a_key_opens_later_does_not_copy() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    let (mut it, mut walks) = (Selecting::default(), 0);
    let button = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
    hears(
        &mut app,
        &mut it,
        &button(mouse::Button::Left),
        from,
        &mut walks,
    );
    let moved = Event::Mouse(mouse::Event::CursorMoved { position: to });
    hears(&mut app, &mut it, &moved, to, &mut walks);
    hears(
        &mut app,
        &mut it,
        &button(mouse::Button::Right),
        from,
        &mut walks,
    );
    assert!(it.offers());
    hears(&mut app, &mut it, &key_down(Named::F10), from, &mut walks);
    assert!(!it.offers());
}

// Run in release mode with `--ignored --nocapture`, with nothing else running.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_a_drag_through_many_texts() {
    println!("| texts | the median move, ms | 95th |");
    for lamps in [1_000, 4_000] {
        let mut app = App::new(move || all_lamps(lamps));
        app.window.resize(Size::new(400.0, 100.0 * lamps as f32));
        app.send(&[]);
        let seen = look(&mut |operation| app.through(operation)).seen;
        let ends = [seen.first(), seen.last()].map(|it| it.expect("a lamp").at.bounds());
        let [from, to] = ends.map(|it| Point::new(it.x + 20.0, it.center_y()));
        app.down(from);
        let moves = (1..=100_u8).map(|step| {
            let position = from + (to - from) * (f32::from(step) / 100.0);
            Event::Mouse(mouse::Event::CursorMoved { position })
        });
        let view = app.view();
        let times = app.window.times(&view, &moves.collect::<Vec<_>>());
        let selected = app.selected().expect("a selection");
        assert_eq!(selected.lines().count(), lamps);
        let mut times: Vec<_> = times.iter().map(|it| it.as_secs_f64() * 1e3).collect();
        times.sort_by(f64::total_cmp);
        println!("| {lamps} | {:.2} | {:.2} |", times[50], times[95]);
    }
}

// The box that has the keyboard copies what is selected in it; where nothing is, the key
// is for what is read.
#[test]
fn a_text_box_copies_its_own_first() {
    let mut app = App::new(a_page);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    let view = app.view();
    let focused = app.in_the_box();
    assert_eq!(app.ctrl('c').as_deref(), Some("lamps"));
    app.ctrl('a');
    assert_eq!(app.ctrl('c').as_deref(), Some("tide"));
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert_eq!(app.window.focused(&view), focused);
}

#[test]
fn the_right_click_menu_of_a_text_copies_what_is_selected() {
    let menu = || Menu::new().item(MenuItem::new("Put out", Sent::Pressed));
    let mut app =
        App::new(move || vec![words(TITLE), words(PARAGRAPH).named("lamps").menu(menu())]);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    let title = app.at(TITLE, 3);
    // Without a selection there is the menu that was there, or none
    app.press(title, mouse::Button::Right);
    assert_eq!(app.window.open_menu(), None);
    app.press(to, mouse::Button::Right);
    assert!(app.window.menu_row("Put out").is_some());
    assert!(app.window.menu_row("Copy").is_none());
    app.press(Point::new(390.0, 310.0), mouse::Button::Left);
    assert_eq!(app.window.open_menu(), None);
    // With one, the menu of the text begins with it, and the window has one
    app.drag(from, to);
    app.press(to, mouse::Button::Right);
    assert!(app.window.menu_row("Put out").is_some());
    assert_eq!(app.choose("Copy").as_deref(), Some("lamps"));
    assert_eq!(app.window.open_menu(), None);
    app.press(title, mouse::Button::Right);
    assert!(app.window.menu_row("Put out").is_none());
    assert_eq!(app.choose("Copy").as_deref(), Some("lamps"));
    assert_eq!(app.window.open_menu(), None);
    assert_eq!(app.selected().as_deref(), Some("lamps"));
    assert_eq!(app.sent, []);
}

// A menu that copies the whole has one *Copy*, which copies what is selected where
// something is.
#[test]
fn a_menu_that_copies_the_whole_copies_what_is_selected() {
    let copy = || MenuItem::new("Copy", Sent::Pressed).copies(PARAGRAPH);
    let menu = move || Menu::new().item(copy());
    let mut app = App::new(move || vec![words(PARAGRAPH).named("lamps").menu(menu())]);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.press(to, mouse::Button::Right);
    assert_eq!(app.choose("Copy").as_deref(), Some(PARAGRAPH));
    app.drag(from, to);
    app.press(to, mouse::Button::Right);
    assert_eq!(app.choose("Copy").as_deref(), Some("lamps"));
    assert_eq!(app.sent, [Sent::Pressed, Sent::Pressed]);
}

// What is scrolled is found where it is seen, and where it is scrolled out of sight a
// press is not for it.
#[test]
fn a_text_in_a_scroller_is_selected_where_it_is_seen() {
    let mut app = App::new(lamps);
    app.point(Point::new(50.0, 200.0));
    let delta = mouse::ScrollDelta::Pixels { x: 0.0, y: -700.0 };
    app.send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);
    let (from, to) = (app.at("Lamp number 20", 5), app.at("Lamp number 20", 14));
    assert!(from.y > 0.0 && from.y < 320.0, "{from:?}");
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("number 20"));
    let hidden = app.text("Lamp number 0").at;
    assert!(!hidden.is_at(hidden.bounds().center()));
}

// The drawing: the letters stand where they stood, on the tint.
#[test]
fn a_selection_is_drawn_behind_its_letters_alone() {
    let mut app = App::new(a_page);
    let before = app.drawn();
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    let bounds = app.text(PARAGRAPH).at.bounds();
    app.drag(from, to);
    app.point(Point::new(1.0, 1.0));
    let after = app.drawn();
    let pixels = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0);
    let changed = pixels.enumerate().filter(|(_, (one, other))| one != other);
    let places: Vec<_> = changed.map(|(at, _)| (at % 400, at / 400)).collect();
    assert!(places.len() > 200, "{}", places.len());
    for (x, y) in places {
        let (x, y) = (x as f32, y as f32);
        assert!(x >= from.x - 2.0 && x <= to.x + 2.0, "{x} {from:?} {to:?}");
        assert!(y >= bounds.y - 1.0 && y <= bounds.y + bounds.height + 1.0);
    }
}

fn a_card() -> Parts {
    let times = row(Kind::GroupRelated, [words("Lit"), words("at dusk")]);
    let card = column(
        Kind::GroupRelated,
        [words("The old lamp"), times, words("by the willow")],
    );
    vec![words(TITLE), card.read_together(), words(PARAGRAPH)]
}

#[test]
fn what_is_read_together_is_selected_through() {
    let mut app = App::new(a_card);
    let (from, to) = (app.at("The old lamp", 4), app.at("by the willow", 2));
    for (from, to) in [(from, to), (to, from)] {
        app.drag(from, to);
        let copied = app.ctrl('c');
        assert_eq!(copied.as_deref(), Some("old lamp\nLit\tat dusk\nby"));
    }
    // Two clicks and a drag go on by words
    let old = app.at("The old lamp", 5);
    app.click(old);
    let lit = app.at("Lit", 1);
    app.drag(old, lit);
    assert_eq!(app.selected().as_deref(), Some("old lamp\nLit"));
    // No further than the card, though the pointer goes on over what is round it
    let (title, paragraph) = (app.at(TITLE, 3), app.at(PARAGRAPH, 3));
    app.drag(from, paragraph);
    let all_below = "old lamp\nLit\tat dusk\nby the willow";
    assert_eq!(app.selected().as_deref(), Some(all_below));
    app.drag(to, title);
    let all_above = "The old lamp\nLit\tat dusk\nby";
    assert_eq!(app.selected().as_deref(), Some(all_above));
    app.click(from);
    app.hold(Modifiers::SHIFT);
    app.click(to);
    assert_eq!(
        app.selected().as_deref(),
        Some("old lamp\nLit\tat dusk\nby")
    );
    app.hold(Modifiers::empty());
    app.click(from);
    app.ctrl('a');
    let all = "The old lamp\nLit\tat dusk\nby the willow";
    assert_eq!(app.ctrl('c').as_deref(), Some(all));
}

fn lamps() -> Parts {
    let lines = (0..40).map(|number| words(format!("Lamp number {number}")));
    let listed = column(Kind::GroupSeparate, lines);
    let lamps = scroller(listed).named("lamps");
    vec![words(TITLE), lamps.read_together()]
}

// The pointer held under the edge scrolls to the end, with no event but the frames.
#[test]
fn a_drag_past_the_edge_of_a_scroller_scrolls_it() {
    let mut app = App::new(lamps);
    let view = app.view();
    let began = app.at("Lamp number 2", 5);
    app.down(began);
    app.point(Point::new(380.0, 380.0));
    let moved = |app: &mut App| app.text("Lamp number 39").at.moved.y;
    let (mut before, mut frames) = (-1.0, 0);
    while moved(&mut app) > before {
        before = moved(&mut app);
        app.window.frame(&view, Instant::now());
        frames += 1;
    }
    assert!(before > 400.0 && frames > 20, "{before} in {frames}");
    app.up();
    let selected = app.selected().expect("a selection");
    let lines: Vec<_> = selected.lines().collect();
    assert_eq!(lines.first(), Some(&"number 2"));
    assert_eq!(lines.last(), Some(&"Lamp number 39"));
    assert_eq!(lines.len(), 38);
    // What is scrolled out of sight is still selected, and can be gone back from
    app.hold(Modifiers::SHIFT);
    let back = app.at("Lamp number 35", 4);
    app.click(back);
    let selected = app.selected().expect("a selection");
    assert!(selected.starts_with("number 2\n"), "{selected}");
    assert!(selected.ends_with("\nLamp number 34\nLamp"), "{selected}");
}

#[path = "reading_passage_tests.rs"]
mod passage;
#[path = "view_pop_up_tests.rs"]
mod pop_up;
