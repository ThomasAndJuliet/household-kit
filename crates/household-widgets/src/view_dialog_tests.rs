// SPDX-License-Identifier: GPL-3.0-only

//! What a person meets in a dialog, in a window that shows one over its view.
//!
//! What every layer has in common is tested with the layers (`window_layers_tests.rs`):
//! that the focus comes back, what is covered, whose a held key is.

use super::*;
use crate::window::fixture::{Mounted, NoMenus, blank, icon, key_down};
use crate::window::{UiEvent, WindowUi};
use cosmic::iced::Point;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::runtime::{UserInterface, user_interface::Cache};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Fell(u32),
    Prune,
    Leave,
    OfThePage,
}
use Message::{Fell, Leave, OfThePage, Prune};

const ROOM: Size = Size::new(640.0, 480.0);
/// The least window of an application
const LEAST: Size = Size::new(360.0, 180.0);

/// The page under the dialog: one button, which fills it
fn page() -> Element<'static, Message> {
    blank(Id::new("page"), ROOM.width, ROOM.height, Some(OfThePage))
}

fn fell(tree: u32) -> ActionButton<Message> {
    ActionButton::primary("Fell", Fell(tree))
}

fn asks(tree: u32, action: ActionButton<Message>) -> Dialog<'static, Message> {
    Dialog::asks(("fell", tree), "Fell the elm?", action, Leave)
}

/// A question with more words than the least window has room for, one of them longer
/// than a line, and three actions
fn long() -> Dialog<'static, Message> {
    let title = "Fell the elm at the harbourmasterscottageandboathousegardens by the old pine?";
    let body = "It took sixty years to grow, and Sam and Robin sit under it. ".repeat(12);
    let asks = Dialog::asks(("fell", 1), title, fell(1), Leave);
    asks.body(body).or("Prune it instead", Prune)
}

type Make = Box<dyn Fn() -> Dialog<'static, Message>>;

/// The window, and what makes the dialog that it shows
struct App {
    window: Mounted,
    shown: Rc<RefCell<Option<Make>>>,
}

impl App {
    fn showing(room: Size, dialog: impl Fn() -> Dialog<'static, Message> + 'static) -> Self {
        let shown = Rc::new(RefCell::new(None));
        let over = shown.clone();
        let window = Mounted::new(room).covered_by(move || {
            let make: std::cell::Ref<'_, Option<Make>> = over.borrow();
            make.as_ref().map(|make| make().layer())
        });
        let mut app = Self { window, shown };
        app.show(dialog);
        app
    }

    fn show(&mut self, dialog: impl Fn() -> Dialog<'static, Message> + 'static) {
        *self.shown.borrow_mut() = Some(Box::new(dialog));
        self.window.frame(&page, Instant::now());
        self.window.frame(&page, Instant::now());
    }

    fn key(&mut self, key: Named) -> Vec<Message> {
        self.window.key(&page, key)
    }

    /// The boxes of what can have the focus, and of what scrolls
    fn found(&mut self) -> Found {
        let mut found = Found::default();
        self.window.operate(&page, &mut found);
        found
    }
}

#[derive(Default)]
struct Found {
    controls: Vec<Rectangle>,
    /// The box of each scroller, the height of what it scrolls, and how far that is moved
    scrollers: Vec<(Rectangle, f32, f32)>,
}

impl Operation for Found {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        assert_ne!(id, Some(&Id::new("page")), "the page is covered");
        self.controls.push(bounds);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        moved: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.scrollers.push((bounds, content.height, moved.y));
    }
}

/// Enter does what the focus is at: the action, but the way out where the action cannot
/// be undone or is not to be had yet
#[test]
fn enter_answers_what_can_be_undone_and_leaves_the_rest() {
    type Asked = fn() -> Dialog<'static, Message>;
    let opened: [(&str, Asked, Message); 5] = [
        ("a question", || asks(1, fell(1)), Fell(1)),
        (
            "what cannot be undone",
            || asks(1, ActionButton::destructive("Fell", Fell(1))),
            Leave,
        ),
        (
            "not ready",
            || asks(1, fell(1).disabled("The saw is in the shed")),
            Leave,
        ),
        ("under way", || asks(1, fell(1).under_way(true)), Leave),
        (
            "something to read",
            || Dialog::tells(("felled", 1), "The elm was felled", Leave),
            Leave,
        ),
    ];
    for (what, dialog, answer) in opened {
        let mut app = App::showing(ROOM, dialog);
        assert_eq!(app.key(Named::Enter), [answer], "{what}");
    }
}

/// The action is first, then the other choice, then the way out, and Tab goes round
#[test]
fn tab_goes_round_in_the_dialog() {
    let mut app = App::showing(ROOM, long);
    for answer in [Fell(1), Prune, Leave, Fell(1)] {
        assert_eq!(app.key(Named::Enter), [answer]);
        app.window.send(&page, &[key_up(Named::Enter)]);
        app.window.tab(&page, false);
    }
    app.window.tab(&page, true);
    app.window.tab(&page, true);
    assert_eq!(app.key(Named::Enter), [Leave], "and back");
}

fn key_up(key: Named) -> Event {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
        ..
    }) = key_down(key)
    else {
        unreachable!("it is a key that goes down");
    };
    Event::Keyboard(keyboard::Event::KeyReleased {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
    })
}

/// Escape leaves, once for a press of it
#[test]
fn escape_leaves_once() {
    let mut app = App::showing(ROOM, || {
        asks(
            1,
            ActionButton::destructive("Fell", Fell(1)).under_way(true),
        )
    });
    assert_eq!(app.key(Named::Escape), [Leave]);
    let mut held = key_down(Named::Escape);
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut held {
        *repeat = true;
    }
    assert_eq!(app.window.send(&page, &[held.clone(), held]), []);
}

/// A press answers the question that it began on, or none
#[test]
fn a_press_does_not_answer_the_question_that_took_the_place_of_its_own() {
    let left = mouse::Button::Left;
    let [down, up] = [
        mouse::Event::ButtonPressed(left),
        mouse::Event::ButtonReleased(left),
    ]
    .map(Event::Mouse);
    let mut app = App::showing(ROOM, || asks(1, fell(1)));
    let at = app.found().controls[0].center();
    app.window.point(&page, at);
    assert_eq!(app.window.send(&page, std::slice::from_ref(&down)), []);
    app.show(|| asks(1, fell(1)).body("It took sixty years to grow."));
    app.show(|| asks(1, fell(1)));
    assert_eq!(app.window.send(&page, std::slice::from_ref(&up)), [Fell(1)]);
    assert_eq!(app.window.send(&page, &[down]), []);
    app.show(|| asks(2, fell(2)));
    assert_eq!(
        app.found().controls[0].center(),
        at,
        "it is under the pointer"
    );
    assert_eq!(app.window.send(&page, &[up]), []);
}

/// The action was pressed, and the dialog stays until it is done: the keyboard is still
/// in it
#[test]
fn the_keyboard_stays_in_a_dialog_whose_action_is_under_way() {
    let mut app = App::showing(ROOM, || asks(1, fell(1)));
    assert_eq!(app.key(Named::Enter), [Fell(1)]);
    app.window.send(&page, &[key_up(Named::Enter)]);
    app.show(|| asks(1, fell(1).under_way(true)));
    assert_eq!(app.key(Named::Enter), [], "it is not done twice");
    app.window.send(&page, &[key_up(Named::Enter)]);
    // It has failed, and can be tried again
    app.show(|| asks(1, fell(1)));
    assert_eq!(app.key(Named::Enter), [Fell(1)]);
}

/// The words are read by the keyboard too, though nothing in them is a stop for Tab
#[test]
fn the_words_scroll_by_the_keyboard() {
    let mut app = App::showing(LEAST, long);
    let (seen, height, _) = app.found().scrollers[0];
    let most = height - seen.height;
    let line = Extent::lines(1).pixels();
    let page_down = seen.height - line;
    for (key, to) in [
        (Named::PageDown, page_down),
        (Named::ArrowDown, page_down + 2.0 * line),
        (Named::ArrowUp, page_down),
        (Named::PageUp, 0.0),
        (Named::ArrowUp, 0.0),
        (Named::End, most),
        (Named::PageDown, most),
        (Named::Home, 0.0),
    ] {
        assert_eq!(app.key(key), []);
        assert_eq!(app.found().scrollers[0].2, to, "{key:?}");
        app.window.send(&page, &[key_up(key)]);
    }
    assert_eq!(app.key(Named::Enter), [Fell(1)], "the focus has not moved");
}

/// A window too low for every arrangement scrolls the dialog as a whole. What has the
/// focus as it opens is in sight all the same, before a key can answer unseen
#[test]
fn what_has_the_focus_is_in_sight_as_the_dialog_opens() {
    let room = Size::new(LEAST.width, 80.0);
    let mut app = App::showing(room, || {
        let action = ActionButton::destructive("Fell the elm and the old pine", Fell(1));
        let asks = asks(1, action).body("It is old. ".repeat(20));
        asks.or("Prune the elm, and leave the old pine", Prune)
    });
    let focused = app.window.focused(&page).expect("Cancel has the focus");
    let (_, _, moved) = *app.found().scrollers.last().expect("the whole scrolls");
    let seen = focused - Vector::new(0.0, moved);
    let window = Rectangle::with_size(room);
    assert!(moved > 0.0 && seen.is_within(&window), "{seen:?}, {moved}");
    // The keys move the words first, and then what is round them
    app.key(Named::Home);
    let [(_, _, words), (_, _, whole)] = app.found().scrollers[..] else {
        panic!("the words scroll in what scrolls");
    };
    assert_eq!((words, whole), (0.0, 0.0));
    let mut turns = Vec::new();
    for _ in 0..2 {
        app.key(Named::End);
        turns.extend(app.found().scrollers.iter().map(|it| it.2 > 0.0));
    }
    assert_eq!(turns, [true, false, true, true]);
    assert_eq!(app.key(Named::Enter), [Leave]);
}

/// Every action is in sight, on as many lines as it needs, and the words scroll: the body
/// alone where three lines of it can be seen, and else the title with it
#[test]
fn every_action_is_in_sight_and_the_words_scroll() {
    let wordy = || {
        let fell = ActionButton::primary("Fell the elm and the old pine by the harbour", Fell(1));
        let title = "Fell the elm at the harbourmasterscottageandboathousegardens?";
        let asks = Dialog::asks(("fell", 1), title, fell, Leave).body("It is old. ".repeat(40));
        asks.or("Prune the elm, and leave the old pine as it is", Prune)
    };
    let mut scrolled = Vec::new();
    let rooms = [
        (LEAST, long as fn() -> _),
        (LEAST, wordy),
        (Size::new(360.0, 260.0), long),
        (Size::new(420.0, 400.0), long),
    ];
    for (room, dialog) in rooms {
        let mut app = App::showing(room, dialog);
        let found = app.found();
        let window = Rectangle::with_size(room);
        assert_eq!(found.controls.len(), 3, "in {room:?}");
        for (at, control) in found.controls.iter().enumerate() {
            assert!(control.is_within(&window), "{control:?} in {room:?}");
            let others = &found.controls[at + 1..];
            assert!(others.iter().all(|other| !other.intersects(control)));
        }
        let [(words, height, moved)] = found.scrollers[..] else {
            panic!("one scroller in {room:?}, not {:?}", found.scrollers);
        };
        assert!(words.is_within(&window) && words.height >= Extent::lines(1).pixels());
        assert!(words.y + words.height <= found.controls[0].y);
        assert!(height > words.height && moved == 0.0);
        app.window.point(&page, words.center());
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 };
        let wheel = Event::Mouse(mouse::Event::WheelScrolled { delta });
        app.window.send(&page, &[wheel]);
        assert!(app.found().scrollers[0].2 > 0.0, "in {room:?}");
        scrolled.push(height);
    }
    let [least, _, low, roomy] = scrolled[..] else {
        panic!("one for each room");
    };
    assert!(least == low && roomy < low, "the title stays: {scrolled:?}");
}

/// Where there is room the dialog is as high as its words, and a press beside it does
/// nothing
#[test]
fn a_short_question_is_shown_whole() {
    let mut app = App::showing(ROOM, || asks(1, fell(1)).body("It is old."));
    assert_eq!(app.found().scrollers, []);
    let beside = Point::new(5.0, 5.0);
    assert_eq!(app.window.press(&page, beside, mouse::Button::Left), []);
}

/// The control that has the focus has it still when the window becomes too low for the
/// arrangement that it was in
#[test]
fn the_focus_stays_where_it_is_from_one_arrangement_to_another() {
    let mut app = App::showing(ROOM, long);
    app.window.tab(&page, false);
    for room in [Size::new(420.0, 400.0), LEAST, ROOM] {
        app.window.resize(room);
        app.window.frame(&page, Instant::now());
        assert_eq!(app.key(Named::Enter), [Prune], "in {room:?}");
        app.window.send(&page, &[key_up(Named::Enter)]);
    }
}

/// A window's messages, which are not those of its view
#[derive(Clone, Debug, PartialEq)]
struct Lifted(Message);

/// What the application gives its window: `dialog` over the page
fn mounted<'a>(
    window: &'a WindowUi<NoMenus>,
    dialog: Dialog<'static, Message>,
) -> Element<'a, UiEvent<NoMenus, Lifted>> {
    let page = page().map(Lifted);
    let mount = window.mount(page, Vec::new(), Lifted);
    mount.dialog(Some(dialog)).into()
}

/// The answers of a dialog are the view's messages, as those of its menus are
#[test]
fn a_dialog_answers_as_the_view_does() {
    let window = WindowUi::new(icon);
    window.set_focused_for_tests(true);
    let mut renderer = crate::test_renderer::renderer();
    let root = mounted(&window, asks(1, fell(1)));
    let mut ui = UserInterface::build(root, ROOM, Cache::default(), &mut renderer);
    let mut sent = Vec::new();
    let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
    let escape = [key_down(Named::Escape)];
    let cursor = mouse::Cursor::Unavailable;
    let _ = ui.update(&escape, cursor, &mut renderer, clipboard, &mut sent);
    let mut sent = sent.into_iter().filter_map(|event| match event {
        UiEvent::Application(message) => Some(message),
        UiEvent::Internal(_) => None,
    });
    assert_eq!((sent.next(), sent.next()), (Some(Lifted(Leave)), None));
}

/// Assistive technology is told what the dialog is and what it says, and nothing of what
/// is under it
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_of_the_dialog_alone() {
    let told = |dialog| {
        let window = WindowUi::new(icon);
        let mut root = mounted(&window, dialog);
        let mut tree = Tree::new(&root);
        tree.diff(&mut root);
        let limits = layout::Limits::new(Size::ZERO, ROOM);
        let renderer = crate::test_renderer::renderer();
        let node = root.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let cursor = mouse::Cursor::Unavailable;
        let tree = (root.as_widget()).a11y_nodes(Layout::new(&node), &tree, cursor);
        let bounds = tree.root()[0]
            .node()
            .bounds()
            .expect("the dialog has a box");
        assert_eq!(bounds.width(), f64::from(measures::SAID_OVER.pixels()));
        assert!(bounds.height() < f64::from(ROOM.height) / 2.0, "{bounds:?}");
        told(&tree)
    };
    let question = asks(1, ActionButton::destructive("Fell", Fell(1))).body("It is old.");
    let expected = [
        "AlertDialog \"Fell the elm?\" \"It is old.\" modal",
        "Paragraph \"Fell the elm?\"",
        "Paragraph \"It is old.\"",
        "Button \"Fell\"",
        "Button \"Cancel\"",
    ];
    assert_eq!(told(question), expected);
    let news = Dialog::tells(("felled", 1), "It was felled", Leave);
    let expected = [
        "Dialog \"It was felled\" modal",
        "Paragraph \"It was felled\"",
        "Button \"Close\"",
    ];
    assert_eq!(told(news), expected);
}

/// What assistive technology is told, a line for each node
#[cfg(feature = "a11y")]
fn told(tree: &iced_accessibility::A11yTree) -> Vec<String> {
    let nodes = tree.root().iter().chain(tree.children());
    let lines = nodes.map(|node| {
        let node = node.node();
        let label = node.label().map(|it| format!(" {it:?}"));
        let description = node.description().map(|it| format!(" {it:?}"));
        let modal = node.is_modal().then_some(" modal");
        assert_eq!(node.live(), None, "it does not speak up by itself");
        format!(
            "{:?}{}{}{}",
            node.role(),
            label.unwrap_or_default(),
            description.unwrap_or_default(),
            modal.unwrap_or_default()
        )
    });
    lines.collect()
}
