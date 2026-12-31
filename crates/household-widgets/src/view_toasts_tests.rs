// SPDX-License-Identifier: GPL-3.0-only

//! What a person meets of a window's toasts, with the clock stopped but where a test lets
//! time go by. Which toasts there are is tested without a window (`toasts_tests.rs`).

use super::*;
use crate::view::Dialog;
use crate::window::fixture::{Mounted, blank, key_down};
use cosmic::iced::keyboard::key::Named;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    OfThePage(&'static str),
    Leave,
    Toast(ToastEvent),
}
use Message::{Leave, OfThePage};

const ROOM: Size = Size::new(640.0, 480.0);
/// The least window of an application
const LEAST: Size = Size::new(360.0, 180.0);
const SECOND: Duration = Duration::from_secs(1);

/// The page under the toasts: two buttons, one over the other, that fill it
fn page() -> Element<'static, Message> {
    let half = |name| blank(Id::new(name), 640.0, 240.0, Some(OfThePage(name)));
    cosmic::widget::column::with_children(vec![half("upper"), half("lower")]).into()
}

/// The page under a header of the toolkit's
fn page_with_a_header() -> Element<'static, Message> {
    let header = cosmic::widget::space().width(640).height(48);
    let nav = cosmic::widget::space().width(100).height(480);
    let content = cosmic::widget::id_container(page(), Id::new("COSMIC_content_container"));
    let under = cosmic::widget::column::with_children(vec![header.into(), content.into()]);
    cosmic::widget::row::with_children(vec![nav.into(), under.into()]).into()
}

/// The window and what its application does with what it is sent
struct App {
    window: Mounted,
    page: fn() -> Element<'static, Message>,
    /// A dialog is open
    asks: Rc<Cell<bool>>,
    /// What was put back
    undone: Vec<&'static str>,
}

impl App {
    fn new(room: Size) -> Self {
        let asks = Rc::new(Cell::new(false));
        let is_asked = asks.clone();
        let window = Mounted::new(room).toasting(Message::Toast);
        let window = window.covered_by(move || {
            let dialog = || Dialog::tells(("tide", ()), "The tide is high", Leave);
            is_asked.get().then(|| dialog().layer())
        });
        let mut app = Self {
            window,
            page,
            asks,
            undone: Vec::new(),
        };
        app.frame();
        app
    }

    /// As it is after what was done
    fn with(room: Size, does: impl FnOnce(&mut Toasts<&'static str>)) -> Self {
        let mut app = Self::new(room);
        app.does(does);
        app
    }

    fn does(&mut self, does: impl FnOnce(&mut Toasts<&'static str>)) {
        does(&mut self.window.toasts);
        self.frame();
    }

    /// The application does what it is sent, and the window is drawn. What the page sent
    fn hear(&mut self, sent: Vec<Message>) -> Vec<Message> {
        let mut left = Vec::new();
        for message in sent {
            match message {
                Message::Toast(event) => self.undone.extend(self.window.toasts.update(event)),
                message => left.push(message),
            }
        }
        left
    }

    fn frame(&mut self) {
        // What it is sent in one frame is shown in the next
        for _ in 0..2 {
            let sent = self.window.frame(&self.page, Instant::now());
            assert_eq!(self.hear(sent), []);
        }
    }

    fn send(&mut self, event: Event) -> Vec<Message> {
        let sent = self.window.send(&self.page, &[event]);
        let sent = self.hear(sent);
        self.frame();
        sent
    }

    fn pass(&mut self, time: Duration) {
        self.window.pass(time);
        self.frame();
    }

    fn point(&mut self, at: Point) {
        let sent = self.window.point(&self.page, at);
        assert_eq!(self.hear(sent), []);
        self.frame();
    }

    fn mouse(&mut self, event: mouse::Event) -> Vec<Message> {
        self.send(Event::Mouse(event))
    }

    fn click(&mut self, at: Point) -> Vec<Message> {
        self.point(at);
        let mut sent = self.mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        sent.extend(self.mouse(mouse::Event::ButtonReleased(mouse::Button::Left)));
        sent
    }

    /// The words of those that there are, the newest first, whether or not they have room
    fn words(&self) -> Vec<&str> {
        let shown = self.window.toasts.shown();
        shown.map(|toast| toast.words.as_str()).collect()
    }

    /// The box of the button `which` of the toast that reads `words`
    fn button(&mut self, words: &str, which: &str) -> Option<Rectangle> {
        let toasts = &self.window.toasts;
        let mut toasts = toasts.all();
        let number = toasts.find(|(toast, _)| toast.words == words)?.0.number;
        drop(toasts);
        let id = Id::from(format!("toast/{number}/{which}"));
        self.found()
            .controls
            .into_iter()
            .find(|it| it.0 == id)
            .map(|it| it.1)
    }

    fn found(&mut self) -> Found {
        let mut found = Found::default();
        self.window.operate(&self.page, &mut found);
        found
    }

    fn focus(&mut self, name: &'static str) {
        let mut focus = operation::focusable::focus::<()>(Id::new(name));
        self.window.operate(&self.page, &mut focus);
        assert_eq!(self.focused(), Some(Id::new(name)));
    }

    fn focused(&mut self) -> Option<Id> {
        let mut probe = FocusProbe::default();
        self.window.operate(&self.page, &mut probe);
        probe.focused
    }

    /// Whether the Undo of the toast that reads `words` has the focus
    fn is_on(&mut self, words: &str) -> bool {
        let mut toasts = self.window.toasts.all();
        let number = toasts.find(|(toast, _)| toast.words == words);
        let undo = number.map(|(toast, _)| format!("toast/{}/undo", toast.number));
        drop(toasts);
        undo.is_some() && self.focused() == undo.map(Id::from)
    }

    fn tab(&mut self) {
        self.window.tab(&self.page, false);
        self.frame();
    }
}

/// What can have the focus, and what scrolls
#[derive(Default)]
struct Found {
    controls: Vec<(Id, Rectangle)>,
    scrollers: Vec<Rectangle>,
}
leaves_the_focus!(Found);
impl LeavesTheFocus for Found {
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: bool) {
        self.controls
            .push((id.expect("each has one").clone(), bounds));
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        _: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.scrollers.push(bounds);
    }
}

const ELM: &str = "Felled the elm";
const PINE: &str = "Felled the pine";
/// Where the newest toast is, and beside it
const ON_IT: Point = Point::new(320.0, 30.0);
const BESIDE_IT: Point = Point::new(40.0, 30.0);

// --- Time ----------------------------------------------------------------------

#[test]
fn a_toast_runs_out_at_its_time() {
    for (undo, lasts) in [(None, 5), (Some("elm"), 10)] {
        let mut app = App::with(ROOM, |toasts| toasts.done(ELM, undo));
        let asked = app.window.asks_for_a_frame_in(&app.page);
        assert_eq!(
            asked,
            Some(lasts * SECOND),
            "and nothing has to wake it before"
        );
        app.pass(lasts * SECOND - Duration::from_millis(1));
        assert_eq!(app.words(), [ELM]);
        app.pass(Duration::from_millis(1));
        assert_eq!(app.words(), [""; 0]);
        assert_eq!(app.undone, [""; 0]);
    }
}

#[test]
fn what_has_ended_stays_until_it_is_closed() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.ended("count", Meaning::Success, "Counted the trees");
    });
    assert_eq!(app.window.asks_for_a_frame_in(&app.page), None);
    app.pass(3600 * SECOND);
    assert_eq!(app.words(), ["Counted the trees"]);
    let close = app
        .button("Counted the trees", "close")
        .expect("it is shown");
    assert_eq!(app.click(close.center()), []);
    assert_eq!(app.words(), [""; 0]);
}

/// Each of these stops the time, and as it ends what was left is left
#[test]
fn the_time_stands_still_while_a_person_can_be_at_a_toast() {
    type Do = fn(&mut App);
    let still: [(&str, Do, Do); 4] = [
        (
            "the pointer",
            |app| app.point(ON_IT),
            |app| {
                app.point(BESIDE_IT);
            },
        ),
        (
            "the focus",
            |app| {
                app.focus("lower");
                app.window.tab(&app.page, false);
            },
            |app| app.focus("lower"),
        ),
        (
            "a dialog",
            |app| app.asks.set(true),
            |app| {
                app.asks.set(false);
            },
        ),
        (
            "a hidden window",
            |app| {
                app.send(Event::Window(window::Event::Resized(Size::new(1.0, 1.0))));
            },
            |app| {
                app.send(Event::Window(window::Event::Resized(Size::new(2.0, 1.0))));
            },
        ),
    ];
    for (what, begins, ends) in still {
        let mut app = App::new(ROOM);
        // The toolkit has no event for it: an application reads the shell's own
        app.window = app.window.hidden_by(|event| match event {
            Event::Window(window::Event::Resized(size)) => Some(size.width == 1.0),
            _ => None,
        });
        app.does(|toasts| toasts.done(ELM, Some("elm")));
        app.pass(4 * SECOND);
        begins(&mut app);
        app.frame();
        app.pass(60 * SECOND);
        assert_eq!(app.words(), [ELM], "{what}");
        ends(&mut app);
        // The focus is moved after the event that asked for it
        app.frame();
        let last = Duration::from_millis(1);
        app.pass(6 * SECOND - last);
        assert_eq!(app.words(), [ELM], "{what}");
        app.pass(last);
        assert_eq!(app.words(), [""; 0], "{what}");
    }
}

#[test]
fn each_toast_has_its_own_time() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, None));
    app.pass(3 * SECOND);
    app.does(|toasts| toasts.done(PINE, None));
    app.pass(2 * SECOND);
    assert_eq!(app.words(), [PINE]);
    app.pass(3 * SECOND);
    assert_eq!(app.words(), [""; 0]);
}

// --- Presses -------------------------------------------------------------------

#[test]
fn a_press_beside_a_toast_reaches_the_view_and_one_on_it_does_not() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.done(ELM, None);
        toasts.done(PINE, None);
    });
    assert_eq!(app.click(ON_IT), []);
    assert_eq!(app.click(BESIDE_IT), [OfThePage("upper")]);
    assert_eq!(app.words(), [PINE, ELM], "neither does anything to them");
}

/// What is held in the view goes on being held where the pointer comes over a toast
#[test]
fn a_press_of_the_views_ends_in_the_view() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, None));
    app.point(BESIDE_IT);
    let press = mouse::Event::ButtonPressed(mouse::Button::Left);
    let release = mouse::Event::ButtonReleased(mouse::Button::Left);
    assert_eq!(app.mouse(press), []);
    app.point(ON_IT);
    assert_eq!(app.mouse(release), [OfThePage("upper")]);
}

#[test]
fn an_undo_puts_back_what_was_done_once() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown").center();
    app.click(undo);
    assert_eq!((app.words(), app.undone.as_slice()), (vec![], &["elm"][..]));
    assert_eq!(app.click(undo), [], "a double click is not the page's");
    assert_eq!(app.undone, ["elm"]);
    app.point(BESIDE_IT);
    assert_eq!(app.click(undo), [OfThePage("upper")], "it has gone");
}

/// The second click of two is on the place of the toast that has gone, and not on the
/// one that would have it next
#[test]
fn a_second_click_undoes_nothing_more() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.done(ELM, Some("elm"));
        toasts.done(PINE, Some("pine"));
    });
    let first = app.button(PINE, "undo").expect("it is shown");
    let second = app.button(ELM, "undo").expect("it is shown");
    app.click(first.center());
    assert_eq!(app.click(first.center()), []);
    assert_eq!(app.undone, ["pine"]);
    assert_eq!(app.button(ELM, "undo"), Some(second));
    app.point(BESIDE_IT);
    assert_eq!(app.button(ELM, "undo"), Some(first), "nobody is there now");
}

/// One that comes is seen, and is not where the pointer is about to press
#[test]
fn one_that_comes_stands_after_the_last_while_the_pointer_is_there() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown");
    app.point(undo.center());
    app.does(|toasts| toasts.done(PINE, Some("pine")));
    app.does(|toasts| toasts.done("Felled the oak", Some("oak")));
    assert_eq!(app.button(ELM, "undo"), Some(undo));
    let tops = |app: &mut App| {
        [ELM, PINE, "Felled the oak"].map(|it| app.button(it, "undo").expect("it is shown").y)
    };
    let [elm, pine, oak] = tops(&mut app);
    assert!(elm < pine && pine < oak);
    app.pass(60 * SECOND);
    assert_eq!(tops(&mut app), [elm, pine, oak], "the time stands still");
    app.point(BESIDE_IT);
    assert_eq!(tops(&mut app), [oak, pine, elm]);
}

/// Where there is no room after the last, one that comes waits
#[test]
fn one_that_comes_waits_where_there_is_no_room() {
    let mut app = App::with(LEAST, |toasts| {
        for words in [ELM, "2", "3"] {
            toasts.done(words, Some("tree"));
        }
    });
    let at = app.button("3", "undo").expect("it is shown");
    app.point(at.center());
    app.does(|toasts| toasts.done(PINE, Some("pine")));
    assert_eq!(app.button("3", "undo"), Some(at));
    assert_eq!(app.button(PINE, "undo"), None);
    app.point(Point::new(5.0, 170.0));
    assert_eq!(app.button(PINE, "undo"), Some(at));
}

/// Other words come to a toast over the one that the pointer is on
#[test]
fn other_words_move_nothing_in_a_hold() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.done(ELM, Some("elm"));
        toasts.ended("harbour", Meaning::Warning, "The tide is high");
    });
    let undo = app.button(ELM, "undo").expect("it is shown");
    app.point(undo.center());
    let words = "The harbour cannot be reached, as the tide is as high as the shed by the pine";
    app.does(|toasts| {
        toasts.ended("harbour", Meaning::Failure, words);
    });
    assert_eq!(app.button(ELM, "undo"), Some(undo));
    app.point(BESIDE_IT);
    let after = app.button(ELM, "undo").expect("it is shown");
    assert!(after.y > undo.y, "{after:?}");
}

/// Only those under it make way for details that the person opens
#[test]
fn details_open_under_the_pointer() {
    const COUNT: &str = "Not counted";
    let mut app = App::with(ROOM, |toasts| {
        toasts.done(ELM, Some("elm"));
        let ended = toasts.ended("count", Meaning::Failure, COUNT);
        ended.details("A gull sat on the elm.\n".repeat(5));
        toasts.done(PINE, Some("pine"));
    });
    let undo = |app: &mut App, words| app.button(words, "undo").expect("it is shown");
    let (pine, elm) = (undo(&mut app, PINE), undo(&mut app, ELM));
    let open = app.button(COUNT, "open").expect("it is shown");
    app.click(open.center());
    assert_eq!(app.button(COUNT, "open"), Some(open));
    assert_eq!(undo(&mut app, PINE), pine);
    assert!(undo(&mut app, ELM).y > elm.y);
    app.click(open.center());
    assert_eq!(undo(&mut app, ELM), elm);
}

/// Six others come while the button is down: it stays under the pointer, and they come
/// when it is released
#[test]
fn an_undo_that_is_pressed_is_not_pushed_away() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown");
    app.point(undo.center());
    app.mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    app.does(|toasts| {
        for words in ["1", "2", "3", "4", "5", "6"] {
            toasts.done(words, None);
        }
    });
    app.pass(60 * SECOND);
    assert_eq!(app.button(ELM, "undo"), Some(undo));
    app.mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert_eq!(app.undone, ["elm"]);
    app.point(BESIDE_IT);
    assert_eq!(app.words(), ["6", "5", "4", "3", "2"]);
    app.pass(5 * SECOND);
    assert_eq!(app.words(), [""; 0]);
    assert_eq!(app.window.toasts.all().count(), 0, "none is kept for ever");
}

/// A key that is released ends no press of the mouse, wherever the pointer is meanwhile
#[test]
fn a_press_ends_with_what_began_it() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown");
    app.point(undo.center());
    app.mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    app.does(|toasts| {
        for words in ["1", "2", "3", "4", "5"] {
            toasts.done(words, None);
        }
    });
    app.point(BESIDE_IT);
    app.send(Event::Keyboard(release_of(Named::Shift)));
    app.point(undo.center());
    app.mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert_eq!(app.undone, ["elm"]);
}

/// The words become others while the button is down on ✕
#[test]
fn what_is_closed_is_what_was_read() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.ended("harbour", Meaning::Success, "Reached the harbour");
    });
    let close = app.button("Reached the harbour", "close").expect("shown");
    app.point(close.center());
    app.mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    app.does(|toasts| {
        toasts.ended("harbour", Meaning::Failure, "Lost the harbour");
    });
    app.mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    assert_eq!(app.words(), ["Lost the harbour"]);
    app.click(close.center());
    assert_eq!(app.words(), [""; 0]);
}

/// The toolkit has the pointer still where a finger was that has been lifted
#[test]
fn a_finger_that_was_lifted_holds_nothing() {
    for comes_first in [true, false] {
        let mut app = App::new(ROOM);
        if comes_first {
            app.does(|toasts| toasts.done(ELM, None));
        }
        let (id, position) = (touch::Finger(1), ON_IT);
        for does in [
            touch::Event::FingerPressed { id, position },
            touch::Event::FingerLifted { id, position },
        ] {
            let sent = app.window.finger(&app.page, does);
            app.hear(sent);
            app.frame();
        }
        if !comes_first {
            app.does(|toasts| toasts.done(ELM, None));
        }
        app.pass(5 * SECOND);
        assert_eq!(app.words(), [""; 0], "it came first: {comes_first}");
    }
}

#[test]
fn a_dialog_covers_the_toasts() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown").center();
    app.asks.set(true);
    app.frame();
    assert_eq!(app.click(undo), []);
    assert_eq!(app.undone, [""; 0]);
    assert_eq!(app.found().controls.len(), 1, "the way out of the dialog");
    app.asks.set(false);
    app.frame();
    app.click(undo);
    assert_eq!(app.undone, ["elm"]);
}

// --- The focus -----------------------------------------------------------------

#[test]
fn a_toast_takes_no_focus_and_its_buttons_come_after_the_views() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    assert_eq!(app.focused(), None);
    app.tab();
    assert_eq!(
        app.focused(),
        Some(Id::new("upper")),
        "the view's are first"
    );

    let mut app = App::new(ROOM);
    app.focus("upper");
    app.does(|toasts| toasts.done(ELM, Some("elm")));
    assert_eq!(app.focused(), Some(Id::new("upper")));
    app.tab();
    assert_eq!(app.focused(), Some(Id::new("lower")));
    app.tab();
    assert!(app.is_on(ELM));
    app.tab();
    assert_eq!(app.focused(), Some(Id::new("upper")));
}

#[test]
fn the_focus_returns_to_what_had_it_before_the_toast() {
    let mut app = App::with(ROOM, |toasts| {
        toasts.done(ELM, Some("elm"));
        toasts.done(PINE, Some("pine"));
    });
    app.focus("lower");
    // By way of the other toast
    app.tab();
    app.tab();
    assert!(app.is_on(ELM));
    app.send(key_down(Named::Enter));
    app.send(Event::Keyboard(release_of(Named::Enter)));
    assert_eq!(app.undone, ["elm"]);
    assert_eq!(app.focused(), Some(Id::new("lower")));
}

/// Six others come while the Undo has the focus, and Enter is for it still
#[test]
fn an_undo_that_has_the_focus_is_not_pushed_away() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    app.focus("lower");
    app.tab();
    app.does(|toasts| {
        for words in ["1", "2", "3", "4", "5", "6"] {
            toasts.done(words, None);
        }
    });
    app.pass(60 * SECOND);
    assert!(app.is_on(ELM));
    assert_eq!(app.send(key_down(Named::Enter)), []);
    assert_eq!(app.undone, ["elm"]);
}

/// The last toast goes as the key goes down, and nothing is on the stack as it comes up
#[test]
fn the_next_toast_is_shown_after_the_last_was_undone_by_a_key() {
    let mut app = App::with(LEAST, |toasts| toasts.done(ELM, Some("elm")));
    let place = app.button(ELM, "undo");
    app.focus("lower");
    app.tab();
    app.send(key_down(Named::Enter));
    app.send(Event::Keyboard(release_of(Named::Enter)));
    assert_eq!(app.undone, ["elm"]);
    app.does(|toasts| toasts.done(PINE, Some("pine")));
    assert_eq!(app.button(PINE, "undo"), place);
    app.pass(10 * SECOND);
    assert_eq!(app.words(), [""; 0]);
}

fn release_of(key: Named) -> keyboard::Event {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
        ..
    }) = key_down(key)
    else {
        panic!("it is a key that goes down");
    };
    keyboard::Event::KeyReleased {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
    }
}

// --- Room ----------------------------------------------------------------------

/// The boxes of the toasts as they are laid out in `room`, the newest first
fn boxes(toasts: &Toasts<&'static str>, room: Size) -> Vec<Rectangle> {
    let ones = toasts.all().map(One::new).collect();
    let mut stack = Stack { ones };
    let mut tree = Tree::new(&stack as &dyn Widget<_, _, _>);
    let limits = layout::Limits::new(Size::ZERO, room);
    let node = stack.layout(&mut tree, &crate::test_renderer::renderer(), &limits);
    let boxes = node.children().iter().map(layout::Node::bounds);
    boxes.filter(|it| it.height > 0.0).collect()
}

#[test]
fn a_toast_is_never_wider_than_the_window_and_the_buttons_go_under_the_words() {
    let words = "Felled the elm at the harbourmasterscottageandboathousegardens by the pine";
    for (room, width) in [
        (ROOM, 320.0),
        (LEAST, 320.0),
        (Size::new(200.0, 300.0), 168.0),
    ] {
        let mut toasts = Toasts::new();
        toasts.done(words, Some("elm"));
        let [toast] = boxes(&toasts, room)[..] else {
            panic!("one is shown");
        };
        assert_eq!(toast.width, width, "{room:?}");
        assert_eq!(toast.center_x(), room.width / 2.0);
        assert!(toast.y + toast.height <= room.height, "{room:?} {toast:?}");
    }
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let beside = app.button(ELM, "undo").expect("it is shown");
    app.does(|toasts| toasts.done(words, Some("elm")));
    let under = app.button(words, "undo").expect("it is shown");
    assert!(
        under.x < beside.x && under.y > beside.y,
        "{beside:?} {under:?}"
    );
}

#[test]
fn the_oldest_are_not_shown_where_the_window_is_too_low() {
    let mut toasts = Toasts::new();
    for words in ["1", "2", "3", "4", "5"] {
        toasts.done(words, Some("a tree"));
    }
    assert_eq!(boxes(&toasts, ROOM).len(), 5);
    let low = boxes(&toasts, Size::new(ROOM.width, LEAST.height));
    assert_eq!(low, boxes(&toasts, ROOM)[..2], "the newest are, at the top");
    for pair in boxes(&toasts, ROOM).windows(2) {
        assert_eq!(pair[1].y - pair[0].y - pair[0].height, SPACE_XXS);
    }
}

/// One of the newest five for which there is no room is out of sight: its news comes at
/// the top
#[test]
fn news_of_one_without_room_comes_as_the_newest() {
    let mut app = App::with(LEAST, |toasts| {
        toasts.ended("harbour", Meaning::Success, "Reached the harbour");
        for words in ["1", "2", "3"] {
            toasts.done(words, Some("a tree"));
        }
    });
    assert_eq!(app.button("Reached the harbour", "close"), None);
    app.does(|toasts| {
        toasts.ended("harbour", Meaning::Failure, "Lost the harbour");
    });
    assert_eq!(app.words(), ["Lost the harbour", "3", "2", "1"]);
    assert!(app.button("Lost the harbour", "close").is_some());
    app.does(|toasts| {
        toasts.ended("harbour", Meaning::Success, "Found the harbour");
        toasts.done("4", None);
        toasts.ended("harbour", Meaning::Failure, "Lost it again");
    });
    assert_eq!(app.words()[1], "Lost it again", "it is in sight");
}

#[test]
fn details_open_in_the_toast_and_give_way_to_the_others() {
    const COUNT: &str = "The trees were not counted";
    let mut app = App::with(Size::new(640.0, 360.0), |toasts| {
        toasts.done(ELM, None);
        let ended = toasts.ended("count", Meaning::Failure, COUNT);
        ended.details("A gull sat on the elm.\n".repeat(40));
    });
    assert_eq!(app.found().scrollers, []);
    let open = app.button(COUNT, "open").expect("it is shown");
    app.click(open.center());
    let line = Extent::<crate::view::High>::lines(1).pixels();
    let [whole] = app.found().scrollers[..] else {
        panic!("the details are open");
    };
    assert!(whole.height > 6.0 * line, "{whole:?}");
    app.point(BESIDE_IT);
    app.does(|toasts| {
        toasts.done("1", None);
        toasts.done("2", None);
    });
    let [lower] = app.found().scrollers[..] else {
        panic!("the details are open");
    };
    assert!(lower.height < whole.height, "{lower:?}");
    assert!(lower.height >= 3.0 * line - 0.01, "{lower:?}");

    let copy = app.button(COUNT, "copy").expect("it is shown");
    app.click(copy.center());
    let copied = app.window.copied.0.as_deref();
    assert_eq!(copied, Some("A gull sat on the elm.\n".repeat(40).as_str()));
    let open = app.button(COUNT, "open").expect("it is shown");
    app.click(open.center());
    assert_eq!(app.found().scrollers, []);
}

#[test]
fn the_toasts_are_over_the_middle_of_the_content() {
    let mut app = App::with(Size::new(740.0, 528.0), |toasts| {
        toasts.ended("count", Meaning::Warning, "Two trees were not counted");
    });
    let before = app.button("Two trees were not counted", "close");
    app.page = page_with_a_header;
    app.frame();
    let after = app.button("Two trees were not counted", "close");
    let (before, after) = (before.expect("shown"), after.expect("shown"));
    assert_eq!((after.x - before.x, after.y - before.y), (50.0, 48.0));
}

// --- Assistive technology ------------------------------------------------------

/// Each says its words itself, once, and a failure at once
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_each_toast_once() {
    use crate::window::WindowUi;
    use crate::window::fixture::{NoMenus, icon};
    use iced_accessibility::accesskit::Live;
    let mut toasts = Toasts::new();
    toasts.done(ELM, Some("elm"));
    let ended = toasts.ended("count", Meaning::Failure, "Not counted");
    ended.details("A gull");
    let which = toasts.shown().next().expect("it is shown").which();
    let _ = toasts.update(ToastEvent(Did::Opened(which, true)));

    let window = WindowUi::<NoMenus>::new(icon);
    let mounted = window.mount(page(), Vec::new(), |message| message);
    let mut root = Element::from(mounted.toasts(&toasts, Message::Toast));
    let mut tree = Tree::new(&root);
    tree.diff(&mut root);
    let limits = layout::Limits::new(Size::ZERO, ROOM);
    let renderer = crate::test_renderer::renderer();
    let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let layout = Layout::new(&node);
    let told = (root.as_widget()).a11y_nodes(layout, &tree, mouse::Cursor::Unavailable);
    let mut lines: Vec<_> = (told.root().iter().chain(told.children()))
        .map(|node| {
            let node = node.node();
            let live = match node.live() {
                Some(Live::Assertive) => " at once",
                Some(Live::Polite) => " politely",
                Some(Live::Off) => " off",
                None => "",
            };
            format!(
                "{:?} {:?}{live}",
                node.role(),
                node.label().unwrap_or_default()
            )
        })
        .collect();
    // What scrolls the details, which is the toolkit's own
    // The page's have no name
    lines.retain(|line| !line.starts_with("Scroll") && !line.starts_with("Button \"\""));
    lines.sort();
    let expected = [
        "Alert \"Failed: Not counted\" at once",
        "Button \"Close\" off",
        "Button \"Copy details\" off",
        "Button \"Hide details\" off",
        "Button \"Undo\" off",
        "Paragraph \"A gull\" off",
        "Status \"Felled the elm\" politely",
    ];
    assert_eq!(lines, expected);
}

// The Undo of a toast is its word: that ends where the room of the toast does, and the
// box round it at the toast's own edge
#[test]
fn the_undo_of_a_toast_ends_with_its_word() {
    let mut app = App::with(ROOM, |toasts| toasts.done(ELM, Some("elm")));
    let undo = app.button(ELM, "undo").expect("it is shown");
    let [toast] = boxes(&app.window.toasts, ROOM)[..] else {
        panic!("one is shown");
    };
    assert_eq!(undo.x + undo.width, toast.x + toast.width);
    assert_eq!(
        Kind::Toast.inset().right,
        crate::button::ButtonLook::Tertiary.inset()
    );
}
