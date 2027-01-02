// SPDX-License-Identifier: GPL-3.0-only

//! What a person meets of a pop-up at a passage, in a window whose application shows one
//! where a passage is selected, and none once that was left.

use super::*;
use crate::text_box::{self, Look, TextBox};
use crate::view::pop_up::box_of;
use crate::view::{Dialog, MenuButton, Passage, PopUp};
use cosmic::Theme;
use cosmic::iced::Length;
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
    /// The comment in the pop-up, where that holds one
    comment: Rc<RefCell<ShortTextBox>>,
    /// The comment is written in now, and not only offered
    is_written: Rc<Cell<bool>>,
    /// It closes the pop-up when that is left
    closes: bool,
    /// What it was sent that opens and closes nothing
    sent: Vec<Sent>,
    /// How often it was told that the pop-up was left
    left: usize,
}

fn offer(at: &Passage) -> PopUp<'static, Sent> {
    let comment = ActionButton::secondary(OFFERED, Sent::Comment);
    PopUp::offers("comment", comment).at(at).left(Sent::Left)
}

/// How wide the words of a comment are
#[expect(
    clippy::disallowed_methods,
    reason = "the width of a card that is made here, for these tests"
)]
const WIDTH: Measure = Measure::named("WIDTH", 280.0);

/// The card of a comment: who and when, its words, and what can be done with it
fn card(at: &Passage, comment: &ShortTextBox) -> PopUp<'static, Sent> {
    let comment: &'static ShortTextBox = Box::leak(Box::new(comment.as_it_is()));
    let menu = Menu::new().item(MenuItem::new("Delete", Sent::Chosen(RowSelect::Toggle)));
    let more = MenuButton::more("More about the comment").named("more");
    let who = row(
        Kind::GroupRelated,
        [words("A. Reader"), words("3 May"), more.opens(menu)],
    );
    let entry = TextEntry::new(comment, Sent::Wrote).borderless_at_rest();
    let entry = entry
        .placeholder("Write a comment")
        .called("Comment")
        .wide(WIDTH);
    let parts = [who.named("who"), entry.named("words")];
    let card = crate::view::frame(Kind::Dialog, column(Kind::GroupRelated, parts));
    PopUp::holds(7, "Comment by A. Reader", card)
        .at(at)
        .left(Sent::Left)
}

impl Reading {
    /// The comment at a passage is open from the start
    fn holding(parts: impl Fn() -> Parts + 'static, passage: Option<Passage>) -> Self {
        let mut reading = Self::new(parts, offer);
        reading.hold(passage);
        reading
    }

    fn hold(&mut self, passage: Option<Passage>) {
        self.is_written.set(true);
        *self.open.borrow_mut() = passage;
        self.frame();
    }

    fn new(
        parts: impl Fn() -> Parts + 'static,
        pop_up: impl Fn(&Passage) -> PopUp<'static, Sent> + 'static,
    ) -> Self {
        Self::within(Mounted::new(Size::new(400.0, 320.0)), parts, pop_up)
    }

    fn within(
        window: Mounted,
        parts: impl Fn() -> Parts + 'static,
        pop_up: impl Fn(&Passage) -> PopUp<'static, Sent> + 'static,
    ) -> Self {
        let open = Rc::new(RefCell::new(None));
        let asks = Rc::new(Cell::new(false));
        let comment = Rc::new(RefCell::new(ShortTextBox::new()));
        let is_written = Rc::new(Cell::new(false));
        let (at, is_asked) = (open.clone(), asks.clone());
        let (written, is_held) = (comment.clone(), is_written.clone());
        let pop_up = move |at: &Passage| match is_held.get() {
            true => card(at, &written.borrow()),
            false => pop_up(at),
        };
        let mut app = App::new(parts);
        app.window = window
            .with_pop_up(move || at.borrow().as_ref().map(&pop_up))
            .covered_by(move || {
                let dialog = || Dialog::tells(("tide", ()), "The tide is high", Sent::Released);
                is_asked.get().then(|| dialog().layer())
            });
        app.window.hold_the_clock();
        let mut reading = Self {
            app,
            open,
            asks,
            comment,
            is_written,
            closes: true,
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
                        if self.closes {
                            *self.open.borrow_mut() = None;
                        }
                    }
                    Sent::Wrote(action) => drop(self.comment.borrow_mut().perform(action)),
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

// Events that came together while the window was busy have one place of the pointer, and
// the pop-up is where the person saw it for all of them
#[test]
fn a_press_after_the_wheel_is_for_it_where_it_was_drawn_last() {
    let mut it = Reading::new(told_lamps, offer);
    it.select("Lamp number 2", 5..11);
    let was = it.drawn(OFFERED).expect("it is open").center();
    it.app.point(was);
    let delta = mouse::ScrollDelta::Pixels { x: 0.0, y: -40.0 };
    let wheel = Event::Mouse(mouse::Event::WheelScrolled { delta });
    let left = mouse::Button::Left;
    let down = Event::Mouse(mouse::Event::ButtonPressed(left));
    let up = Event::Mouse(mouse::Event::ButtonReleased(left));
    let view = it.app.view();
    let sent = it.app.window.send_at_once(&view, &[wheel, down, up]);
    it.app.sent.extend(sent);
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

/// Scrolls all that is in it with every second frame, and asks for no new layout. The
/// kit's scroller asks for one in the frame after
struct Drifts {
    content: Element<'static, Sent>,
    frames: Rc<Cell<usize>>,
}

struct Drift;
crate::focus::leaves_the_focus!(Drift);
impl crate::focus::LeavesTheFocus for Drift {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        state.scroll_by(AbsoluteOffset { x: 0.0, y: 6.0 }, bounds, content);
    }
}

impl Widget<Sent, Theme, Renderer> for Drifts {
    forward_widget!(Sent, Theme, Renderer; children, diff, size, layout, operate, draw, mouse_interaction, overlay);

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Sent>,
        viewport: &Rectangle,
    ) {
        let content = self.content.as_widget_mut();
        let trees = &mut tree.children;
        content.update_in(
            trees, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if matches!(
            event,
            Event::Window(cosmic::iced::window::Event::RedrawRequested(_))
        ) {
            self.frames.set(self.frames.get() + 1);
            if self.frames.get().is_multiple_of(2) {
                content.operate_in(trees, layout, renderer, &mut Drift);
            }
        }
    }
}

// A view scrolls in a frame too, as it does of itself after the wheel. The pop-up is drawn
// in its new place in that same frame.
#[test]
fn it_goes_with_a_text_that_a_frame_scrolls() {
    let page = App::new(told_lamps).view();
    let count = Rc::new(Cell::new(0));
    let view = move || {
        let (content, frames) = (page(), count.clone());
        Element::new(Drifts { content, frames })
    };
    let passage = Passage::within("Lamp number 5", 5..11);
    let mut window =
        Mounted::new(Size::new(400.0, 480.0)).with_pop_up(move || passage.as_ref().map(offer));
    let mut frames = Vec::new();
    for _ in 0..12 {
        let drawn = window.words_drawn(&view);
        let at = |words: &str| {
            drawn
                .iter()
                .find(|(_, said)| said == words)
                .map(|it| it.0.y)
        };
        let text = at("Lamp number 5").expect("the text");
        frames.push((text, at(OFFERED).expect("it is open") - text));
    }
    let moves = frames
        .array_windows()
        .filter(|[one, next]| next.0 < one.0 - 5.0);
    assert!(moves.count() > 4, "{frames:?}");
    let is_by_it = |(_, under): &(f32, f32)| (under - frames[0].1).abs() < 0.6;
    assert!(frames.iter().all(is_by_it), "{frames:?}");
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

// --- What is held ---

/// As [`told_page`], where the application does not follow what is selected
fn kept_page() -> Parts {
    let mut page = a_page();
    page[1] = words(PARAGRAPH).named("verse");
    page
}

/// As [`kept_page`], with its box over the verse, where the pop-up does not lie
fn box_first() -> Parts {
    let mut page = kept_page();
    page.truncate(5);
    let entry = page.pop();
    page.truncate(2);
    entry.into_iter().chain(page).collect()
}

fn lamps_of_the_verse() -> Option<Passage> {
    Passage::within("verse", 4..9)
}

impl Reading {
    fn types(&mut self, letters: &str) {
        for letter in letters.chars() {
            self.app.send(&[typing(letter)]);
            self.frame();
        }
    }

    fn written(&self) -> String {
        self.comment.borrow().value().to_owned()
    }

    fn is_in_it(&mut self) -> bool {
        let pop_up = self.pop_up();
        self.focused().is_some_and(|it| it.is_within(&pop_up))
    }
}

#[test]
fn the_keyboard_goes_into_it_and_back_to_where_it_was() {
    let mut it = Reading::new(kept_page, offer);
    let before = it.app.in_the_box();
    it.hold(lamps_of_the_verse());
    assert!(it.is_in_it());
    it.types("ebb");
    assert_eq!(
        (it.written().as_str(), it.sent.as_slice()),
        ("ebb", &[][..])
    );
    it.key(Named::Escape);
    assert_eq!((it.left, it.focused()), (1, before));
    it.types("s");
    assert_eq!(it.sent, [Sent::Typed]);
}

// What is offered gives way to what it asked for, by a press and by a key
#[test]
fn from_an_offer_the_keyboard_goes_back_to_where_it_was_before_that() {
    for by_key in [false, true] {
        let mut it = Reading::new(told_page, offer);
        let before = it.app.in_the_box();
        it.select(PARAGRAPH, 4..9);
        let at = it.drawn(OFFERED).expect("it is open").center();
        match by_key {
            true => {
                it.tab();
                it.key(Named::Enter);
            }
            false => it.click(at),
        }
        assert_eq!(it.sent, [Sent::Comment]);
        let passage = it.open.borrow().clone();
        it.hold(passage);
        assert!(it.is_in_it());
        it.app.send(&[keyboard_up(Named::Enter)]);
        it.types("ebb");
        assert_eq!(it.written(), "ebb");
        it.key(Named::Escape);
        assert_eq!(it.focused(), before, "by key: {by_key}");
    }
}

#[test]
fn tab_goes_round_in_it() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    let first = it.focused();
    let mut stops = Vec::new();
    while stops.last() != Some(&first) && stops.len() < 9 {
        stops.push(it.tab());
        assert!(it.is_in_it(), "{stops:?}");
    }
    assert_eq!(stops.len(), 2, "the menu's button and the box: {stops:?}");
}

#[test]
fn a_press_beside_it_leaves_it_and_then_does_what_it_does() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    it.closes = false;
    it.types("eb");
    let pop_up = it.pop_up();
    let button = it.drawn(BUTTON);
    // The card can lie over the button, and so the title is pressed then
    let at = it.app.at(TITLE, 3);
    assert!(!pop_up.contains(at));
    it.app.down(at);
    assert_eq!(it.app.sent.first(), Some(&Sent::Left));
    it.app.up();
    it.frame();
    // What was written is there, and it is gone on with
    assert_eq!((it.left, it.written().as_str()), (1, "eb"));
    assert_eq!(it.pop_up(), pop_up);
    assert!(button.is_some() && !it.is_in_it());
    it.tab();
    while !it.is_in_it() {
        it.tab();
    }
    let in_it = it.focused().expect("a control").center();
    it.click(Point::new(in_it.x, pop_up.y + pop_up.height - 20.0));
    it.types("b");
    assert_eq!((it.left, it.written().as_str()), (1, "ebb"));
}

#[test]
fn who_presses_in_the_view_goes_on_there() {
    let mut it = Reading::new(box_first, offer);
    let in_the_box = it.tab().expect("the box");
    it.click(Point::new(1.0, 1.0));
    it.hold(lamps_of_the_verse());
    it.closes = false;
    assert!(!it.pop_up().contains(in_the_box.center()));
    it.click(in_the_box.center());
    assert_eq!((it.left, it.focused()), (1, Some(in_the_box)));
    it.types("s");
    assert_eq!(
        (it.sent.as_slice(), it.written().as_str()),
        (&[Sent::Typed][..], "")
    );
    *it.open.borrow_mut() = None;
    it.frame();
    assert_eq!(it.focused(), Some(in_the_box));
}

// Escape leaves it, and the application has a reason to show it still
#[test]
fn after_escape_who_writes_goes_on_where_it_stays_open() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    it.closes = false;
    it.types("eb");
    let words = it.focused();
    it.key(Named::Escape);
    assert_eq!((it.left, it.focused()), (1, words));
    it.types("b");
    assert_eq!(it.written(), "ebb");
}

// It was left by the press, and Escape is for what is used now
#[test]
fn escape_in_the_view_is_not_for_one_that_stays_open() {
    let mut it = Reading::new(box_first, offer);
    let in_the_box = it.tab().expect("the box").center();
    it.hold(lamps_of_the_verse());
    it.closes = false;
    it.click(in_the_box);
    it.key(Named::Escape);
    assert_eq!(it.left, 1);
}

impl Reading {
    /// The application gives the keyboard to the control of this name. The runtime tells
    /// an operation which window it goes through, and it then looks for its target in one
    /// pass and gives it the focus in the next; otherwise it does both in one
    fn give(&mut self, name: &Id, is_told: bool) {
        let view = self.app.view();
        let target = name.clone();
        let mut step: Box<dyn Operation> = Box::new(operation::focusable::focus::<()>(target));
        let window = cosmic::iced::window::Id::unique();
        loop {
            if is_told {
                step.set_window_id(window);
            }
            self.app.window.operate(&view, &mut *step);
            match step.finish() {
                operation::Outcome::Chain(next) => step = next,
                operation::Outcome::None | operation::Outcome::Some(()) => break,
            }
        }
        self.frame();
    }

    /// The name of what has the keyboard
    fn named(&mut self) -> Id {
        let mut probe = crate::focus::FocusProbe::default();
        self.app.through(&mut probe);
        probe.focused.expect("it has a name")
    }
}

// A shortcut for the search box, as somebody writes
#[test]
fn what_the_application_gives_the_keyboard_to_has_it() {
    for is_told in [false, true] {
        let mut it = Reading::new(box_first, offer);
        let search = it.tab();
        let name = it.named();
        it.hold(lamps_of_the_verse());
        it.closes = false;
        it.types("eb");
        it.give(&name, is_told);
        assert_eq!((it.left, it.focused()), (1, search), "told: {is_told}");
        it.types("s");
        assert_eq!(it.sent, [Sent::Typed]);
        assert_eq!((it.left, it.written().as_str()), (1, "eb"));
        // One that is not there takes it from nobody
        it.hold(None);
        it.hold(lamps_of_the_verse());
        assert!(it.is_in_it());
        it.give(&Id::new("nowhere"), is_told);
        assert!(it.is_in_it());
        assert_eq!(it.left, 1);
    }
}

#[test]
fn tab_stays_in_one_with_a_single_control() {
    let reply = |at: &Passage| {
        let reply = ActionButton::secondary("Reply", Sent::Comment);
        held(reply, at)
    };
    let mut it = Reading::new(box_first, reply);
    *it.open.borrow_mut() = lamps_of_the_verse();
    it.frame();
    for _ in 0..3 {
        assert!(it.is_in_it());
        it.tab();
    }
    assert_eq!(it.left, 0);
}

/// A pop-up that holds this
fn held(content: impl IntoPart<'static, Sent>, at: &Passage) -> PopUp<'static, Sent> {
    PopUp::holds(9, "Comment", content).at(at).left(Sent::Left)
}

/// A text box of several lines, as an application draws it that gives it no name. It is as
/// high as its text
struct SeveralLines(&'static TextBox);

impl std::hash::Hash for SeveralLines {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.text().hash(state);
    }
}

impl crate::view::Leaf<'static, Sent> for SeveralLines {
    fn view(&self, _: crate::view::Level) -> Element<'static, Sent> {
        let lines = self.0.text().split('\n').count() as f32;
        let editor = text_box::editor(self.0, Look::normal(), Sent::Lines);
        let editor = editor.height(Length::Fixed(24.0 * lines + 16.0));
        text_box::wrap(editor, self.0, Sent::Lines)
    }
}

/// A comment of several lines under a button
fn of_several_lines(written: Rc<RefCell<String>>, is_named: bool) -> Reading {
    let pop_up = move |at: &Passage| {
        let lines = TextBox::starting_with(&written.borrow(), text_box::Caret::End);
        let lines: &'static TextBox = Box::leak(Box::new(lines));
        let resolve = ActionButton::secondary("Resolve", Sent::Comment);
        let lines = crate::view::leaf(SeveralLines(lines)).wide(WIDTH);
        let lines = match is_named {
            true => lines.named("lines"),
            false => lines,
        };
        let parts = [resolve.named("resolve"), lines];
        held(
            crate::view::frame(Kind::Dialog, column(Kind::GroupRelated, parts)),
            at,
        )
    };
    let mut it = Reading::new(kept_page, pop_up);
    *it.open.borrow_mut() = lamps_of_the_verse();
    it.frame();
    it
}

impl Reading {
    /// What was typed into the box of several lines, put at the end of `written`
    fn writes(&mut self, event: Event, written: &RefCell<String>) {
        self.app.send(&[event]);
        for sent in std::mem::take(&mut self.app.sent) {
            let Sent::Lines(action) = sent else {
                panic!("the box has the keyboard, and not what sent {sent:?}");
            };
            let now = written.borrow().clone();
            let mut lines = TextBox::<()>::starting_with(&now, text_box::Caret::End);
            let _ = lines.perform(action);
            *written.borrow_mut() = lines.text();
        }
        self.frame();
    }
}

#[test]
fn the_keyboard_goes_into_a_box_of_several_lines() {
    let written = Rc::new(RefCell::new(String::new()));
    let mut it = of_several_lines(written.clone(), true);
    assert!(it.is_in_it());
    it.writes(typing('e'), &written);
    assert_eq!(written.borrow().as_str(), "e");
}

// The comment grows until it has to scroll, and is made shorter again
#[test]
fn who_writes_goes_on_as_it_begins_to_scroll_and_ends() {
    for is_named in [true, false] {
        let written = Rc::new(RefCell::new(String::from("e")));
        let mut it = of_several_lines(written.clone(), is_named);
        let high = it.pop_up().height;
        for lines in 1..=20 {
            it.writes(key_down(Named::Enter), &written);
            assert_eq!(written.borrow().matches('\n').count(), lines);
            assert!(
                it.focused().is_some(),
                "after {lines} lines, named: {is_named}"
            );
        }
        let scrolled = it.pop_up().height;
        assert!(scrolled > high && scrolled < 320.0, "{scrolled}");
        for lines in (0..20).rev() {
            it.writes(key_down(Named::Backspace), &written);
            assert_eq!(written.borrow().matches('\n').count(), lines);
            assert!(
                it.focused().is_some(),
                "down to {lines} lines, named: {is_named}"
            );
        }
        assert_eq!(it.pop_up().height, high);
    }
}

// --- Out of sight ---

/// As [`told_lamps`], with a button over them
fn lamps_and_a_button() -> Parts {
    let mut parts = told_lamps();
    parts.insert(
        1,
        ActionButton::secondary(BUTTON, Sent::Pressed).named("light"),
    );
    parts
}

#[test]
fn tab_does_not_come_to_it_out_of_sight() {
    let at = || Passage::within("Lamp number 2", 5..11);
    for is_held in [false, true] {
        let mut it = Reading::new(lamps_and_a_button, offer);
        let button = it.tab().expect("the button");
        it.closes = false;
        it.is_written.set(is_held);
        *it.open.borrow_mut() = at();
        it.frame();
        if is_held {
            it.click(Point::new(1.0, 1.0));
            assert!(!it.is_in_it());
        }
        it.scroll(OVER, -700.0);
        for _ in 0..3 {
            assert_eq!(it.tab(), Some(button), "held: {is_held}");
        }
        it.scroll(OVER, 2_000.0);
        it.tab();
        assert!(it.is_in_it(), "held: {is_held}");
    }
}

// Its button is not pressed by somebody who does not see it
#[test]
fn an_offer_that_goes_out_of_sight_gives_the_keyboard_back() {
    let mut it = Reading::new(lamps_and_a_button, offer);
    let button = it.tab();
    *it.open.borrow_mut() = Passage::within("Lamp number 2", 5..11);
    it.frame();
    it.tab();
    assert!(it.is_in_it());
    it.scroll(OVER, -700.0);
    assert_eq!(it.focused(), button);

    // And where nothing had it before, nothing has it
    let mut it = Reading::new(told_lamps, offer);
    it.select("Lamp number 2", 5..11);
    it.tab();
    assert!(it.is_in_it());
    it.scroll(OVER, -700.0);
    assert_eq!(it.focused(), None);
}

// --- Its passage goes ---

#[test]
fn what_is_half_written_stays_where_it_was_as_its_text_goes() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    it.types("eb");
    let pop_up = it.pop_up();
    it.app.shows(|| vec![words(TITLE)]);
    it.types("b");
    assert_eq!((it.left, it.written().as_str()), (0, "ebb"));
    assert_eq!(it.pop_up(), pop_up);
    assert!(it.drawn("A. Reader").is_some());

    // And where its text was never there
    let mut it = Reading::holding(kept_page, Passage::within("gone", 4..9));
    assert!(it.drawn("A. Reader").is_some() && it.is_in_it());
}

#[test]
fn another_in_its_place_gives_back_to_where_the_first_would_have() {
    let other = |at: &Passage| {
        let reply: &'static ShortTextBox = Box::leak(Box::new(ShortTextBox::new()));
        let entry = TextEntry::new(reply, Sent::Wrote);
        PopUp::holds(8, "Reply", entry.called("Reply"))
            .at(at)
            .left(Sent::Left)
    };
    let mut it = Reading::new(kept_page, other);
    let before = it.app.in_the_box();
    it.hold(lamps_of_the_verse());
    let first = it.focused();
    it.is_written.set(false);
    it.frame();
    assert!(it.is_in_it() && it.focused() != first);
    it.key(Named::Escape);
    assert_eq!(it.focused(), before);
}

#[test]
fn what_has_no_room_is_scrolled() {
    let tall = |at: &Passage| {
        let lines = (0..30).map(|it| words(format!("Reply {it}")));
        let card = crate::view::frame(Kind::Card, column(Kind::GroupRelated, lines));
        PopUp::holds(9, "Replies", card).at(at).left(Sent::Left)
    };
    let mut it = Reading::new(kept_page, tall);
    *it.open.borrow_mut() = lamps_of_the_verse();
    it.frame();
    let pop_up = it.pop_up();
    let text = it.app.text(PARAGRAPH).at.bounds();
    assert!(pop_up.y >= text.y + text.height, "{pop_up:?} at {text:?}");
    assert!(pop_up.y + pop_up.height <= 320.0, "{pop_up:?}");
    assert!(it.drawn("Reply 0").is_some());
    it.scroll(pop_up.center(), -5_000.0);
    assert!(it.drawn("Reply 29").is_some());
    assert_eq!(it.pop_up(), pop_up);
}

// --- In a list ---

/// Rows that each hold a name and a text, which has a name of its own
fn letters(state: &'static crate::view::ListState, without: Option<usize>) -> Parts {
    let numbers = (0..200).filter(|number| Some(*number) != without);
    let numbers: &'static imbl::Vector<usize> = Box::leak(Box::new(numbers.collect()));
    let group = Group::new(Kind::GroupSeparate, "letters").rows(
        crate::view::Rows::of(numbers, |number| format!("row-{number}")),
        |number| {
            let text = words(format!("Letter number {number}")).named(format!("text-{number}"));
            column(Kind::GroupRelated, [words("From the harbour"), text])
        },
    );
    let list = crate::view::list(state, |_| Sent::Scrolled).groups([group]);
    let width = ColumnWidth::between(WIDE, WIDE);
    let list = list.in_one_column(width).grows().named("letters");
    vec![list.on_passage(Sent::Passage)]
}

const OVER: Point = Point::new(60.0, 300.0);

// The row is not built any more, and the text in it has another name than the row
#[test]
fn it_goes_with_its_row_and_comes_back_with_it() {
    let state = a_list_state();
    let mut it = Reading::new(move || letters(state, None), offer);
    it.select("Letter number 2", 0..6);
    assert!(it.drawn(OFFERED).is_some());
    it.scroll(OVER, -4_000.0);
    assert!(it.drawn("Letter number 2").is_none());
    assert_eq!((it.left, it.drawn(OFFERED)), (0, None));
    it.scroll(OVER, 9_000.0);
    assert!(it.drawn(OFFERED).is_some());

    it.scroll(OVER, -4_000.0);
    it.app.shows(move || letters(state, Some(2)));
    it.frame();
    assert!(it.open.borrow().is_none());
}

#[test]
fn typing_brings_its_row_back() {
    for down in [-500.0, -4_000.0] {
        let state = a_list_state();
        let mut it = Reading::new(move || letters(state, None), offer);
        it.hold(Passage::within("text-2", 0..6));
        it.types("eb");
        it.scroll(OVER, down);
        // It is not on the screen, and no press or key but those of a text brings it back
        assert_eq!(it.drawn("A. Reader"), None);
        it.app.send(&[key_down(Named::Shift)]);
        it.frame();
        assert_eq!(it.drawn("A. Reader"), None);
        it.types("b");
        it.frame();
        assert!(it.drawn("Letter number 2").is_some(), "{down}");
        assert!(it.drawn("A. Reader").is_some() && it.is_in_it());
        assert_eq!((it.left, it.written().as_str()), (0, "ebb"));
        // It was brought back once, and the person can go away again
        it.scroll(OVER, down);
        assert_eq!(it.drawn("A. Reader"), None);
    }
}

#[test]
fn typing_brings_its_text_back_in_a_scroller() {
    let mut it = Reading::new(told_lamps, offer);
    it.hold(Passage::within("Lamp number 2", 5..11));
    it.scroll(OVER, -700.0);
    assert_eq!(it.drawn("A. Reader"), None);
    it.types("e");
    assert!(it.drawn("Lamp number 2").is_some() && it.drawn("A. Reader").is_some());
}

// --- With the other layers ---

/// Assistive technology is told of it where it is drawn and pressed
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_where_it_stands() {
    use cosmic::iced::advanced::layout::Limits;
    use iced_accessibility::accesskit::Role;
    let size = Size::new(400.0, 320.0);
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    let pop_up = it.pop_up();
    let window = crate::window::WindowUi::<crate::window::fixture::NoMenus>::new(
        crate::window::fixture::icon,
    );
    for (is, role) in [(true, Role::Dialog), (false, Role::Group)] {
        let at = lamps_of_the_verse().expect("a passage");
        let shown = match is {
            true => card(&at, &ShortTextBox::new()),
            false => offer(&at),
        };
        let mount = window.mount((it.app.view())(), Vec::new(), |message| message);
        let mut root = Element::from(mount.over(Some(shown.layer())));
        let mut tree = Tree::new(&root);
        tree.diff(&mut root);
        let renderer = crate::test_renderer::renderer();
        let limits = Limits::new(Size::ZERO, size);
        let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let cursor = mouse::Cursor::Unavailable;
        let told = (root.as_widget()).a11y_nodes(Layout::new(&node), &tree, cursor);
        let nodes = told.root().iter().chain(told.children());
        let mut its = nodes.map(|node| node.node()).filter(|it| it.role() == role);
        let its = its.next().expect("it is told of");
        let bounds = its.bounds().expect("its box");
        assert_eq!(its.label(), is.then_some("Comment by A. Reader"));
        if is {
            assert_eq!((bounds.x0 as f32, bounds.y0 as f32), (pop_up.x, pop_up.y));
            assert_eq!((bounds.x1 - bounds.x0) as f32, pop_up.width);
        }
        assert!(bounds.y0 > 0.0);
    }
}

#[test]
fn a_menu_inside_it_is_the_windows_ordinary_menu() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    let words = it.focused();
    let more = it.tab().expect("the menu's button");
    it.key(Named::Enter);
    assert!(it.app.window.menu_row("Delete").is_some());
    it.app.send(&[keyboard_up(Named::Enter)]);
    it.key(Named::Escape);
    it.app.send(&[keyboard_up(Named::Escape)]);
    assert!(it.app.window.menu_row("Delete").is_none());
    assert_eq!((it.left, it.focused()), (0, Some(more)));

    it.click(more.center());
    let row = it
        .app
        .window
        .menu_row("Delete")
        .expect("it is open")
        .center();
    it.click(row);
    assert_eq!((it.left, it.sent.len()), (0, 1), "{:?}", it.sent);
    assert!(it.drawn("A. Reader").is_some() && words.is_some());
}

#[test]
fn a_dialog_over_it_gives_the_keyboard_back_to_it() {
    let mut it = Reading::holding(kept_page, lamps_of_the_verse());
    let before = it.focused();
    it.asks.set(true);
    it.frame();
    assert_ne!(it.focused(), before);
    it.key(Named::Escape);
    assert_eq!((it.sent.as_slice(), it.left), (&[Sent::Released][..], 0));
    it.asks.set(false);
    it.frame();
    assert_eq!(it.focused(), before);
    it.app.send(&[keyboard_up(Named::Escape)]);
    it.types("ebb");
    assert_eq!(it.written(), "ebb");
}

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

// --- For a person to look at ---

/// Draws pop-ups at passages of a text, light and dark, as
/// `popup-at-passage-{light,dark}.ppm` in `HOUSEHOLD_EVIDENCE_DIR`: what is offered; a
/// comment being written, and the same at rest; what is offered at the lower edge.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_pop_ups_at_passages() {
    const WIDE: f32 = 560.0;
    const HIGH: f32 = 250.0;
    const TEXT: &str = "The harbour lies open to the west, and a boat that comes in after dark \
        keeps the two lights in one line until the mole is behind it. The pilot's notes say \
        that the sand moves each winter, so the depths on the older chart are not to be \
        trusted within a cable of the bar. At low water the channel is narrow and turns twice.";
    let dir = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR");
    let page = || {
        let text = crate::view::leaf(crate::view::Text::new(TextStyle::Interface, TEXT));
        vec![crate::view::frame(Kind::Page, text.named("text")).on_passage(Sent::Passage)]
    };
    let low = move || {
        let mut lines: Parts = (0..3)
            .map(|it| words(format!("Lamp number {it}")))
            .collect();
        lines.extend(page());
        lines
    };
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let mut pixels = Vec::new();
        for is_low in [false, true] {
            let window = Mounted::new(Size::new(WIDE, HIGH)).under(theme.clone());
            let parts: Box<dyn Fn() -> Parts> = match is_low {
                true => Box::new(low),
                false => Box::new(page),
            };
            let mut it = Reading::within(window, parts, offer);
            let text = it.app.text(TEXT).at.bounds();
            let line = |number: f32| text.y + 20.0 * number + 10.0;
            let first = if is_low { 3.0 } else { 1.0 };
            let from = Point::new(text.x + 150.0, line(first));
            it.app
                .drag(from, Point::new(text.x + 30.0, line(first + 1.0)));
            it.app.point(Point::new(2.0, 2.0));
            it.frame();
            pixels.push(it.app.drawn());
            if !is_low {
                *it.comment.borrow_mut() =
                    ShortTextBox::starting_with("Is the older chart still sold?");
                it.closes = false;
                it.is_written.set(true);
                it.frame();
                pixels.push(it.app.drawn());
                it.click(Point::new(2.0, 2.0));
                pixels.push(it.app.drawn());
            }
        }
        let high = HIGH * pixels.len() as f32;
        let mut ppm = format!("P6\n{WIDE} {high}\n255\n").into_bytes();
        for pixel in pixels.concat().as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        let file = std::path::Path::new(&dir).join(format!("popup-at-passage-{name}.ppm"));
        std::fs::write(file, ppm).expect("write the picture");
    }
}
