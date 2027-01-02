// SPDX-License-Identifier: GPL-3.0-only

//! What a person meets of a pop-up at a passage, in a window whose application shows one
//! where a passage is selected, and none once that was left.

use super::*;
use crate::view::pop_up::box_of;
use crate::view::{Dialog, Passage, PopUp};
use std::cell::Cell;

const LONG: &str = "The lamps are lit at dusk, one after the other, from the end of the \
                    pier to the gate, and they burn until the boats have come in.";
const OFFERED: &str = "Comment";

/// The application: the page, and the passage that its pop-up is open at
struct Reading {
    app: App,
    open: Rc<RefCell<Option<Passage>>>,
    /// A dialog is open
    asks: Rc<Cell<bool>>,
    /// What it was sent that opens and closes nothing
    sent: Vec<Sent>,
    /// How often it was told that the pop-up was left
    left: usize,
}

fn offer(at: &Passage) -> PopUp<'static, Sent> {
    let comment = ActionButton::secondary(OFFERED, Sent::Comment);
    PopUp::offers("comment", comment).at(at).left(Sent::Left)
}

impl Reading {
    fn new(
        parts: impl Fn() -> Parts + 'static,
        pop_up: impl Fn(&Passage) -> PopUp<'static, Sent> + 'static,
    ) -> Self {
        let open = Rc::new(RefCell::new(None));
        let asks = Rc::new(Cell::new(false));
        let (at, is_asked) = (open.clone(), asks.clone());
        let mut app = App::new(parts);
        app.window = Mounted::new(Size::new(400.0, 320.0))
            .with_pop_up(move || at.borrow().as_ref().map(&pop_up))
            .covered_by(move || {
                let dialog = || Dialog::tells(("tide", ()), "The tide is high", Sent::Released);
                is_asked.get().then(|| dialog().layer())
            });
        let mut reading = Self {
            app,
            open,
            asks,
            sent: Vec::new(),
            left: 0,
        };
        reading.frame();
        reading
    }

    /// The application does what it was sent, and the window is drawn
    fn frame(&mut self) {
        for _ in 0..3 {
            for sent in std::mem::take(&mut self.app.sent) {
                match sent {
                    Sent::Passage(passage) => *self.open.borrow_mut() = passage,
                    Sent::Left => {
                        self.left += 1;
                        *self.open.borrow_mut() = None;
                    }
                    Sent::Scrolled => {}
                    sent => self.sent.push(sent),
                }
            }
            let view = self.app.view();
            let sent = self.app.window.frame(&view, Instant::now());
            self.app.sent.extend(sent);
        }
    }

    /// Selects the letters `bytes` of a text of one line
    fn select(&mut self, says: &str, bytes: Range<usize>) {
        let (from, to) = (self.app.at(says, bytes.start), self.app.at(says, bytes.end));
        self.app.drag(from, to);
        self.frame();
    }

    fn click(&mut self, at: Point) {
        self.app.click(at);
        self.frame();
    }

    fn key(&mut self, key: Named) {
        self.app.send(&[key_down(key)]);
        self.frame();
    }

    fn scroll(&mut self, at: Point, y: f32) {
        self.app.scroll(at, y);
        self.frame();
    }

    /// Where these words are drawn
    fn drawn(&mut self, words: &str) -> Option<Rectangle> {
        let view = self.app.view();
        let drawn = self.app.window.words_drawn(&view).into_iter();
        let mut its = drawn.filter(|(_, said)| said == words);
        its.next().map(|(at, _)| at)
    }

    fn pop_up(&mut self) -> Rectangle {
        box_of(&mut |operation| self.app.through(operation)).expect("a pop-up")
    }

    fn focused(&mut self) -> Option<Rectangle> {
        let view = self.app.view();
        self.app.window.focused(&view)
    }

    fn tab(&mut self) -> Option<Rectangle> {
        let view = self.app.view();
        self.app.window.tab(&view, false)
    }
}

/// Lines in a scroller, each of them known by its words and told of where it is selected
fn told_lamps() -> Parts {
    let lines = (0..40).map(|number| {
        let name = format!("Lamp number {number}");
        words(name.clone()).named(name)
    });
    let listed = column(Kind::GroupSeparate, lines);
    let lamps = scroller(listed).named("lamps").read_together();
    vec![words(TITLE), lamps.on_passage(Sent::Passage)]
}

fn told_page() -> Parts {
    let mut page = a_page();
    page[1] = words(PARAGRAPH).named("verse").on_passage(Sent::Passage);
    page
}

// --- Its place ---

// The first thing of all: no layout comes between the wheel and the frame.
#[test]
fn it_goes_with_its_text_as_that_is_scrolled() {
    let mut it = Reading::new(told_lamps, offer);
    it.select("Lamp number 2", 5..11);
    let text = it.app.text("Lamp number 2").at.bounds();
    let drawn = it.drawn(OFFERED).expect("it is open");
    assert!(drawn.y > text.y + text.height, "{drawn:?} under {text:?}");

    it.scroll(text.center(), -40.0);
    let scrolled = it.app.text("Lamp number 2").at.moved.y;
    assert!(scrolled > 20.0, "{scrolled}");
    let after = it.drawn(OFFERED).expect("it is open still");
    assert!((drawn.y - after.y - scrolled).abs() < 1.0, "{after:?}");

    // It is pressed where it is drawn, and read out there
    assert!(it.pop_up().contains(after.center()));
    it.click(after.center());
    assert_eq!(it.sent, [Sent::Comment]);
}

// A batch of events that came while the window was busy
#[test]
fn a_press_after_the_wheel_is_for_it_where_it_is_then() {
    let mut it = Reading::new(told_lamps, offer);
    it.select("Lamp number 2", 5..11);
    let was = it.drawn(OFFERED).expect("it is open").center();
    let text = it.app.text("Lamp number 2").at.bounds();
    it.app.point(text.center());
    let delta = mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 };
    it.app
        .send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);
    let scrolled = it.app.text("Lamp number 2").at.moved.y;
    it.app.click(Point::new(was.x, was.y - scrolled));
    it.frame();
    assert_eq!(it.sent, [Sent::Comment]);
}

#[test]
fn it_is_not_there_while_its_text_is_out_of_sight() {
    let mut it = Reading::new(told_lamps, offer);
    it.select("Lamp number 2", 5..11);
    let at = it.drawn(OFFERED).expect("it is open").center();
    let over = Point::new(50.0, 250.0);
    it.scroll(over, -700.0);
    assert_eq!(it.drawn(OFFERED), None);
    it.click(at);
    assert_eq!(it.sent, []);

    it.scroll(over, 2_000.0);
    it.select("Lamp number 2", 5..11);
    it.scroll(over, -700.0);
    it.scroll(over, 2_000.0);
    assert!(it.drawn(OFFERED).is_some(), "it is back");
    assert_eq!(it.left, 0);
}

// A passage over several lines, at each edge of the window. It is never on it.
#[test]
fn it_is_in_the_window_and_never_on_its_passage() {
    let window = Rectangle::with_size(Size::new(400.0, 320.0));
    let long = || words(LONG).named("long").on_passage(Sent::Passage);
    let high = move || vec![long()];
    let low = move || {
        let mut lines: Parts = (0..40).map(|it| words(format!("Lamp {it}"))).collect();
        lines.push(long());
        vec![scroller(column(Kind::GroupSeparate, lines)).named("lamps")]
    };
    let pages: [Box<dyn Fn() -> Parts>; 2] = [Box::new(high), Box::new(low)];
    for (number, page) in pages.into_iter().enumerate() {
        let mut it = Reading::new(page, offer);
        it.scroll(Point::new(50.0, 200.0), -5_000.0);
        let text = it.app.text(LONG).at.bounds();
        assert!(text.height > 30.0, "{text:?} has more than one line");
        let (left, right) = (text.x + 1.0, text.x + text.width - 1.0);
        let (first, last) = (text.y + 5.0, text.y + text.height - 5.0);
        // From the left edge, and from the right one
        for from in [left, right - 30.0] {
            it.app
                .drag(Point::new(from, first), Point::new(left + 60.0, last));
            it.frame();
            let pop_up = it.pop_up();
            assert!(it.drawn(OFFERED).is_some());
            assert!(pop_up.is_within(&window), "{pop_up:?}");
            let on_it = pop_up.intersection(&text);
            assert_eq!(on_it, None, "{pop_up:?} on {text:?}");
            let is_above = pop_up.y < text.y;
            assert_eq!(is_above, number == 1, "{pop_up:?} at {text:?}");
        }
    }
}

// --- The person goes on ---

#[test]
fn who_is_typing_goes_on_typing() {
    let mut it = Reading::new(told_page, offer);
    let focused = it.app.in_the_box();
    it.select(PARAGRAPH, 4..9);
    assert!(it.drawn(OFFERED).is_some());
    assert_eq!(it.focused(), focused);
    it.app.send(&[typing('s')]);
    it.frame();
    assert_eq!(it.sent, [Sent::Typed]);
    assert!(it.drawn(OFFERED).is_some());
}

#[test]
fn a_press_on_it_is_for_it_alone() {
    let mut it = Reading::new(told_page, offer);
    it.select(PARAGRAPH, 4..9);
    let at = it.drawn(OFFERED).expect("it is open").center();
    it.app.press(at, mouse::Button::Right);
    it.frame();
    assert!(it.app.window.open_menu().is_none());
    it.click(at);
    assert_eq!(it.sent, [Sent::Comment]);
    assert_eq!(it.app.selected().as_deref(), Some("lamps"));
}

#[test]
fn a_press_beside_it_goes_on_to_the_view() {
    let mut it = Reading::new(
        || {
            let mut page = told_page();
            page.truncate(2);
            page.extend((0..3).map(|_| words("…")));
            page.push(ActionButton::secondary(BUTTON, Sent::Pressed).into());
            page
        },
        offer,
    );
    it.select(PARAGRAPH, 4..9);
    let button = it.drawn(BUTTON).expect("the button").center();
    it.click(button);
    assert_eq!(it.sent, [Sent::Pressed]);
}

#[test]
fn a_right_press_on_what_is_selected_opens_its_menu() {
    let mut it = Reading::new(told_page, offer);
    it.select(PARAGRAPH, 4..9);
    let at = it.app.at(PARAGRAPH, 6);
    it.app.press(at, mouse::Button::Right);
    it.frame();
    assert!(it.app.window.menu_row("Copy").is_some());
    assert!(it.drawn(OFFERED).is_some());
}

#[test]
fn tab_comes_to_it_after_the_view_and_what_had_the_focus_has_it_again() {
    let mut it = Reading::new(told_page, offer);
    let in_the_box = it.app.in_the_box();
    it.select(PARAGRAPH, 4..9);
    let on_it = it.tab().expect("its button");
    assert!(on_it.is_within(&it.pop_up()), "{on_it:?}");
    it.key(Named::Escape);
    assert_eq!((it.left, it.drawn(OFFERED)), (1, None));
    assert_eq!(it.focused(), in_the_box);
}

// --- It goes ---

#[test]
fn escape_leaves_it_and_what_is_selected_goes_at_the_next() {
    let mut it = Reading::new(told_page, offer);
    it.select(PARAGRAPH, 4..9);
    it.key(Named::Escape);
    assert_eq!((it.left, it.drawn(OFFERED)), (1, None));
    assert_eq!(it.app.selected().as_deref(), Some("lamps"));
    let up = keyboard_up(Named::Escape);
    it.app.send(&[up]);
    it.key(Named::Escape);
    assert_eq!(it.app.selected(), None);
}

fn keyboard_up(key: Named) -> Event {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
        ..
    }) = key_down(key)
    else {
        panic!("it goes down");
    };
    Event::Keyboard(keyboard::Event::KeyReleased {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
    })
}

// The passage is kept by the application, and not told by what is selected
#[test]
fn it_is_left_once_as_its_passage_goes_and_stays_where_the_text_changes_before_it() {
    let verse = |says: &'static str| move || vec![words(TITLE), words(says).named("verse")];
    let mut it = Reading::new(verse(PARAGRAPH), offer);
    *it.open.borrow_mut() = Passage::within("verse", 4..9);
    it.frame();
    let before = it.drawn(OFFERED).expect("it is open");
    // The application counts the bytes anew
    it.app.shows(verse("All of the lamps are lit at dusk."));
    *it.open.borrow_mut() = Passage::within("verse", 11..16);
    it.frame();
    let after = it.drawn(OFFERED).expect("it is open");
    assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
    assert_eq!(it.left, 0);

    it.app.shows(|| vec![words(TITLE)]);
    it.frame();
    assert_eq!((it.left, it.drawn(OFFERED)), (1, None));
    it.frame();
    assert_eq!(it.left, 1);
}

// --- With the other layers ---

#[test]
fn a_dialog_is_over_it() {
    let mut it = Reading::new(told_page, offer);
    // As an application that keeps the passage: a press in the dialog selects nothing else
    let passage = Passage::within("verse", 4..9);
    *it.open.borrow_mut() = passage.clone();
    it.frame();
    let at = it.drawn(OFFERED).expect("it is open").center();
    it.asks.set(true);
    it.frame();
    it.click(at);
    it.key(Named::Escape);
    // The dialog's answer, and nothing of the pop-up's
    assert_eq!((it.sent.as_slice(), it.left), (&[Sent::Released][..], 0));
    it.asks.set(false);
    *it.open.borrow_mut() = passage;
    it.frame();
    it.click(at);
    assert_eq!(it.sent.last(), Some(&Sent::Comment));
}

#[test]
fn each_window_has_its_own() {
    let mut one = Reading::new(told_page, offer);
    let mut other = Reading::new(told_lamps, offer);
    one.select(PARAGRAPH, 4..9);
    other.select("Lamp number 3", 5..11);
    one.key(Named::Escape);
    assert_eq!((one.left, other.left), (1, 0));
    assert!(one.drawn(OFFERED).is_none() && other.drawn(OFFERED).is_some());
}
