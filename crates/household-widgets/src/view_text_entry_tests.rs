// SPDX-License-Identifier: GPL-3.0-only

//! The text entry in a view (`view_text_entry.rs`, `text_entry.rs`): what a person who types
//! must never lose, what assistive technology is told, and how the box looks. The box's
//! history, its selection and its keys are tested with what it holds
//! (`short_text_box_tests.rs`), and the search box in `view_search_box_tests.rs`.

use super::*;
use crate::short_text_box::Caret;
use crate::spacing::{SPACE_M, SPACE_XS, control_height, toggle_height};
use crate::text_style::tests::WithInterfaceSize;
use crate::view::{InterfaceSize, Kind, SearchBox, check, column, stages};
use crate::window::fixture::{Mounted, blank};
use cosmic::iced::advanced::input_method;
use cosmic::iced::keyboard::{self, Modifiers, key, key::Named};
use cosmic::iced::{Color, Event, Point, Rectangle, Size, mouse, window};
use std::cell::{Cell, RefCell};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Did(Action),
    Submitted,
    Pressed,
    Came(u8),
    Went(u8),
}

const ROOM: Size = Size::new(300.0, 160.0);
/// In the box, at the end of what is typed
const IN_BOX: Point = Point::new(250.0, 16.0);

/// An application with one box, and what a test changes of it
#[derive(Clone)]
struct App(Rc<Shown>);

struct Shown {
    typed: RefCell<&'static ShortTextBox>,
    disabled: Cell<bool>,
    status: RefCell<Option<Status>>,
    has_button: Cell<bool>,
    submits: Cell<bool>,
}

impl App {
    fn new(typed: &str) -> Self {
        Self(Rc::new(Shown {
            typed: RefCell::new(kept(ShortTextBox::starting_with(typed))),
            disabled: Cell::new(false),
            status: RefCell::new(None),
            has_button: Cell::new(false),
            submits: Cell::new(true),
        }))
    }

    fn view(&self) -> impl Fn() -> Element<'static, Sent> + use<> {
        let app = self.0.clone();
        move || {
            let typed: &'static ShortTextBox = *app.typed.borrow();
            let mut entry = TextEntry::new(typed, Sent::Did)
                .status(app.status.borrow().clone())
                .disabled(app.disabled.get().then_some("The harbour is closed"));
            if app.has_button.get() {
                entry = entry.button(cross());
            }
            if app.submits.get() {
                entry = entry.on_submit(Sent::Submitted);
            }
            page(entry.called("Name"))
        }
    }

    /// Does what was sent, as an application does, and answers what else there was
    fn perform(&self, sent: Vec<Sent>) -> Vec<Sent> {
        let mut others = Vec::new();
        for sent in sent {
            let Sent::Did(action) = sent else {
                others.push(sent);
                continue;
            };
            let mut now = self.0.typed.borrow().as_it_is();
            now.perform(action);
            *self.0.typed.borrow_mut() = kept(now);
        }
        others
    }

    fn value(&self) -> &'static str {
        self.0.typed.borrow().value()
    }
}

/// A box that lives as long as a mounted view's elements are asked to
fn kept(typed: ShortTextBox) -> &'static ShortTextBox {
    Box::leak(Box::new(typed))
}

fn page(part: impl Into<Part<'static, Sent>>) -> Element<'static, Sent> {
    stages([] as [Part<'_, Sent>; 0], part.into()).into()
}

fn cross() -> IconButton<Sent> {
    let picture = cosmic::widget::icon::from_name("edit-clear-symbolic");
    IconButton::new(picture, "Look", Sent::Pressed)
}

fn typing(letter: &'static str) -> Event {
    held(keyboard::Key::Character(letter.into()), Modifiers::empty())
}

/// `key` goes down with `modifiers`
fn held(key: keyboard::Key, modifiers: Modifiers) -> Event {
    let text = match &key {
        keyboard::Key::Character(letter) if !modifiers.control() => Some(letter.clone()),
        _ => None,
    };
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        modifiers,
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        text,
        repeat: false,
    })
}

fn named(key: Named) -> Event {
    held(keyboard::Key::Named(key), Modifiers::empty())
}

/// `app` in a window, pressed at the end of what is in it
fn pressed(app: &App) -> Mounted {
    let mut window = Mounted::new(ROOM);
    let view = app.view();
    window.frame(&view, Instant::now());
    app.perform(window.press(&view, IN_BOX, mouse::Button::Left));
    assert!(window.focused(&view).is_some());
    window
}

// ---------------------------------------------------------------------------
// What must not be lost
// ---------------------------------------------------------------------------

// The words under the box come and go while a person types, by what they type. The box
// keeps the focus, and each letter lands where the caret was.
#[test]
fn typing_goes_on_as_the_words_under_the_box_come_and_go() {
    let app = App::new("pie");
    let mut window = pressed(&app);
    let view = app.view();
    window.key(&view, Named::ArrowLeft);
    for (letter, status) in [
        ("n", Some(Status::failure("No such tree"))),
        ("e", Some(Status::warning("There are two"))),
        ("s", None),
    ] {
        app.perform(window.send(&view, &[typing(letter)]));
        *app.0.status.borrow_mut() = status;
        window.frame(&view, Instant::now());
    }
    assert_eq!(app.value(), "pinese");
}

// Disabled under a person's hands: nothing they type is done, nor goes to the application as
// its shortcuts. The box has the focus still, and enabled again the next letter lands where
// the caret was.
#[test]
fn a_box_that_is_disabled_while_it_has_the_focus_keeps_it() {
    let app = App::new("elm");
    let mut window = pressed(&app);
    let view = app.view();
    window.key(&view, Named::ArrowLeft);
    app.0.disabled.set(true);
    window.frame(&view, Instant::now());
    let paste = held(keyboard::Key::Character("v".into()), Modifiers::CTRL);
    let undo = held(keyboard::Key::Character("z".into()), Modifiers::CTRL);
    for event in [typing("x"), named(Named::Backspace), paste, undo] {
        assert!(!window.leaves(&view, event.clone()), "{event:?}");
        assert_eq!(window.send(&view, &[event]), []);
    }
    // Enter submits nothing, and is the page's
    assert!(window.leaves(&view, named(Named::Enter)));
    assert_eq!(app.value(), "elm");
    assert!(window.focused(&view).is_some());
    app.0.disabled.set(false);
    app.perform(window.send(&view, &[typing("a")]));
    assert_eq!(app.value(), "elam");
}

// A disabled box that has not the focus is no stop, and a press gives it none.
#[test]
fn a_disabled_box_is_not_gone_to() {
    let app = App::new("elm");
    app.0.disabled.set(true);
    let mut window = Mounted::new(ROOM);
    let view = app.view();
    window.frame(&view, Instant::now());
    assert_eq!(window.press(&view, IN_BOX, mouse::Button::Left), []);
    assert_eq!(window.focused(&view), None);
}

// Enter that comes while an input method has a word chooses the word. The word would not be
// in what is submitted.
#[test]
fn enter_does_not_submit_what_an_input_method_still_has() {
    let app = App::new("");
    let mut window = pressed(&app);
    let view = app.view();
    let said = |event| Event::InputMethod(event);
    let composing = input_method::Event::Preedit("wil".into(), None);
    window.send(&view, &[said(input_method::Event::Opened), said(composing)]);
    assert_eq!(window.send(&view, &[named(Named::Enter)]), []);
    let given = said(input_method::Event::Commit("willow".into()));
    assert_eq!(app.perform(window.send(&view, &[given])), []);
    assert_eq!(app.value(), "willow");
    let sent = window.send(&view, &[named(Named::Enter)]);
    assert_eq!(sent, [Sent::Submitted]);
}

// The keys that are no text's go on: to the page, to the application.
#[test]
fn what_is_no_key_of_the_box_goes_on() {
    let app = App::new("elm");
    app.0.submits.set(false);
    let mut window = pressed(&app);
    let view = app.view();
    let letter = |letter: &'static str| keyboard::Key::Character(letter.into());
    for event in [
        named(Named::Enter),
        named(Named::ArrowUp),
        named(Named::ArrowDown),
        held(letter("k"), Modifiers::CTRL),
        held(letter("k"), Modifiers::ALT),
        held(keyboard::Key::Named(Named::ArrowLeft), Modifiers::ALT),
    ] {
        assert!(window.leaves(&view, event.clone()), "{event:?}");
    }
    assert!(!window.leaves(&view, named(Named::ArrowLeft)));
    assert!(window.leaves(&view, named(Named::Escape)));
    assert_eq!(window.focused(&view), None, "Escape let go of it");
}

// With a modifier Enter and Escape are the application's, but that Shift+Enter submits.
#[test]
fn enter_and_escape_with_a_modifier_go_on() {
    let app = App::new("elm");
    let mut window = pressed(&app);
    let view = app.view();
    for key in [Named::Enter, Named::Escape] {
        for modifiers in [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO] {
            let event = held(keyboard::Key::Named(key), modifiers);
            assert_eq!(window.send(&view, std::slice::from_ref(&event)), []);
            assert!(window.leaves(&view, event), "{key:?} {modifiers:?}");
        }
    }
    assert!(window.focused(&view).is_some());
    let submits = held(keyboard::Key::Named(Named::Enter), Modifiers::SHIFT);
    assert_eq!(window.send(&view, &[submits]), [Sent::Submitted]);
}

// Enter submits, and the application disables the box while it works. The key is still down:
// its repeats are the same press, and no one else's.
#[test]
fn enter_that_is_held_is_the_boxs_also_once_it_is_disabled() {
    let submitted = || {
        let app = App::new("elm");
        let mut window = pressed(&app);
        let sent = window.send(&app.view(), &[named(Named::Enter)]);
        assert_eq!(sent, [Sent::Submitted]);
        (app, window)
    };
    let mut again = named(Named::Enter);
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut again {
        *repeat = true;
    }
    let (app, mut window) = submitted();
    app.0.disabled.set(true);
    window.frame(&app.view(), Instant::now());
    assert!(!window.leaves(&app.view(), again.clone()));
    // Or the box submits nothing any more. Pressed once more, Enter is the form's,
    // and so are its repeats
    let (app, mut window) = submitted();
    app.0.submits.set(false);
    window.frame(&app.view(), Instant::now());
    assert!(!window.leaves(&app.view(), again.clone()));
    assert!(window.leaves(&app.view(), named(Named::Enter)));
    assert!(window.leaves(&app.view(), again));
}

// Escape lets go of the box while the button is down. The pointer that moves on selects
// nothing there, which the next letter would replace.
#[test]
fn a_drag_ends_as_the_focus_leaves() {
    let app = App::new("elm");
    let mut window = pressed(&app);
    let view = app.view();
    window.send(&view, &[PRESS]);
    window.key(&view, Named::Escape);
    window.point(&view, Point::new(3.0, 16.0));
    assert!(window.tab(&view, false).is_some());
    app.perform(window.send(&view, &[typing("s")]));
    assert_eq!(app.value(), "elms");
}

// The application hears once that a box has the focus, and once that it lost it, whatever
// gave it or took it; and of the box that is left before the box that is come to, wherever
// the two stand.
#[test]
fn the_focus_is_told_whatever_moves_it() {
    let [first, second] = [(), ()].map(|()| kept(ShortTextBox::new()));
    let entry = |typed, number| {
        TextEntry::new(typed, Sent::Did)
            .on_focus(Sent::Came(number))
            .on_unfocus(Sent::Went(number))
            .called("Name")
    };
    let view = move || {
        page(column(
            Kind::GroupRelated,
            [entry(first, 1), entry(second, 2)],
        ))
    };
    let view: &dyn Fn() -> Element<'static, Sent> = &view;
    let mut window = Mounted::new(ROOM);
    let mut told = |does: &dyn Fn(&mut Mounted) -> Vec<Sent>| {
        let mut sent = does(&mut window);
        for _ in 0..2 {
            sent.extend(window.send(view, &[redraws()]));
        }
        sent
    };
    let press = |at| move |window: &mut Mounted| window.press(view, at, mouse::Button::Left);
    let tab = |back| {
        move |window: &mut Mounted| {
            window.tab(view, back);
            Vec::new()
        }
    };
    let (one, two) = (IN_BOX, Point::new(IN_BOX.x, IN_BOX.y + 40.0));
    let below = Point::new(150.0, 150.0);
    assert_eq!(told(&press(one)), [Sent::Came(1)]);
    assert_eq!(told(&press(two)), [Sent::Went(1), Sent::Came(2)]);
    assert_eq!(told(&press(one)), [Sent::Went(2), Sent::Came(1)]);
    assert_eq!(told(&press(one)), [], "it has it already");
    assert_eq!(told(&tab(false)), [Sent::Went(1), Sent::Came(2)]);
    assert_eq!(told(&tab(true)), [Sent::Went(2), Sent::Came(1)]);
    // For the tabs of a window: the box keeps the focus
    let tabs = held(keyboard::Key::Named(Named::Tab), Modifiers::CTRL);
    assert_eq!(
        told(&|window| window.send(view, std::slice::from_ref(&tabs))),
        []
    );
    assert_eq!(told(&press(below)), [Sent::Went(1)]);
    assert_eq!(told(&press(one)), [Sent::Came(1)]);
    assert_eq!(
        told(&|window| window.key(view, Named::Escape)),
        [Sent::Went(1)]
    );
}

// A log that is pasted by mistake. Each step goes through the text a few times, and not once
// for each of its characters.
#[test]
fn a_long_text_is_gone_through_a_few_times() {
    use crate::characters::work_of;
    let log = "é tide ".repeat(100_000 / 7);
    let app = App::new("");
    let mut window = pressed(&app);
    let view = app.view();
    let pasted = Event::InputMethod(input_method::Event::Commit(log.clone()));
    let work = work_of(|| {
        app.perform(window.send(&view, &[pasted]));
        window.frame(&view, Instant::now());
        app.perform(window.send(&view, &[typing("s")]));
        window.frame(&view, Instant::now());
    });
    assert_eq!(app.value().len(), log.len() + 1);
    assert!(work > log.len(), "it is counted");
    assert!(work < 100 * log.len(), "{} times", work / log.len());
}

// The button in the box is pressed, and the caret is where it was.
#[test]
fn a_press_on_the_button_in_the_box_leaves_the_caret() {
    let app = App::new("elm");
    app.0.has_button.set(true);
    let mut window = pressed(&app);
    let view = app.view();
    window.key(&view, Named::ArrowLeft);
    let button = Point::new(ROOM.width - 16.0, 16.0);
    let sent = window.press(&view, button, mouse::Button::Left);
    assert_eq!(app.perform(sent), [Sent::Pressed]);
    app.perform(window.send(&view, &[typing("a")]));
    assert_eq!(app.value(), "elam");
}

// The focus that comes back by the keyboard or the application finds the caret where it was,
// with what was selected.
#[test]
fn the_focus_finds_the_caret_where_it_was() {
    let app = App::new("elm");
    let mut window = pressed(&app);
    let view = app.view();
    window.key(&view, Named::ArrowLeft);
    let below = Point::new(150.0, 150.0);
    window.press(&view, below, mouse::Button::Left);
    assert_eq!(window.focused(&view), None);
    assert!(window.tab(&view, false).is_some());
    app.perform(window.send(&view, &[typing("a")]));
    assert_eq!(app.value(), "elam");
}

// The right button where nothing is selected puts the caret there, so that Paste goes where
// the person pointed; on what is selected it leaves that.
#[test]
fn the_menu_is_for_where_it_was_asked_for() {
    let app = App::new("elm");
    let mut window = pressed(&app);
    let view = app.view();
    window.press(&view, Point::new(3.0, 16.0), mouse::Button::Right);
    window.key(&view, Named::Escape);
    app.perform(window.send(&view, &[typing("h")]));
    assert_eq!(app.value(), "helm");
    let all = held(keyboard::Key::Character("a".into()), Modifiers::CTRL);
    window.send(&view, &[all]);
    window.press(&view, Point::new(20.0, 16.0), mouse::Button::Right);
    window.key(&view, Named::Escape);
    app.perform(window.send(&view, &[typing("x")]));
    assert_eq!(app.value(), "x");
}

/// What is sent as the row `number` of the box's menu is chosen, and how many rows there are
fn chosen(mut element: Element<'_, Sent>, number: usize) -> (Vec<Sent>, usize) {
    use cosmic::iced::Vector;
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, Shell, clipboard::Null, layout};
    let renderer = crate::test_renderer::renderer();
    let mut tree = Tree::new(element.as_widget());
    let limits = layout::Limits::new(Size::ZERO, ROOM);
    let node = (element.as_widget_mut()).layout(&mut tree, &renderer, &limits);
    let (at, all) = (Layout::new(&node), Rectangle::with_size(ROOM));
    let mut sent = Vec::new();
    let mut hears = |element: &mut Element<'_, Sent>, tree: &mut Tree, event: &Event| {
        let mut shell = Shell::new(&mut sent);
        let over = mouse::Cursor::Available(IN_BOX);
        let widget = element.as_widget_mut();
        widget.update(
            tree, event, at, over, &renderer, &mut Null, &mut shell, &all,
        );
    };
    let press = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
    hears(&mut element, &mut tree, &press(mouse::Button::Right));
    let shown = (element.as_widget_mut()).overlay(&mut tree, at, &renderer, &all, Vector::ZERO);
    let mut shown = shown.expect("the menu is open");
    let menu = shown.as_overlay_mut();
    let card = menu.layout(&renderer, Size::new(ROOM.width, 600.0));
    let rows = Layout::new(&card).children().next().expect("its card");
    let count = rows.children().count();
    if let Some(row) = rows.children().nth(number) {
        let position = row.bounds().center();
        let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let moved = Event::Mouse(mouse::Event::CursorMoved { position });
        for event in [moved, press(mouse::Button::Left), up] {
            menu.update(
                &event,
                Layout::new(&card),
                mouse::Cursor::Available(position),
                &renderer,
                &mut Null,
                &mut Shell::new(&mut Vec::new()),
            );
        }
    }
    drop(shown);
    let frame = Event::Window(window::Event::RedrawRequested(Instant::now()));
    hears(&mut element, &mut tree, &frame);
    (sent, count)
}

// After Cut, Copy, Paste, Select all and a line, the menu has Undo and Redo, which are the
// box's. What there is no step for does nothing. A secret has neither.
#[test]
fn its_menu_has_undo_and_redo() {
    let typed = || {
        let mut typed: ShortTextBox = ShortTextBox::starting_with("elm");
        typed.replace("pine", Caret::End);
        typed
    };
    let mut undone = typed();
    undone.perform(Action::Undo);
    for (typed, undo, redo) in [
        (kept(typed()), vec![Sent::Did(Action::Undo)], vec![]),
        (kept(undone), vec![], vec![Sent::Did(Action::Redo)]),
    ] {
        let entry = || TextEntry::new(typed, Sent::Did).into();
        assert_eq!(chosen(entry(), 5), (undo, 7));
        assert_eq!(chosen(entry(), 6), (redo, 7));
    }
    let entry = TextEntry::secret(secret("willow"), Sent::Did);
    assert_eq!(chosen(entry.into(), 5), (vec![], 4));
}

// A mark that joins the letter before it is one character with it, for the caret too.
#[test]
fn a_mark_joins_the_letter_that_it_is_typed_after() {
    let app = App::new("e");
    let mut window = pressed(&app);
    let view = app.view();
    app.perform(window.send(&view, &[typing("\u{301}")]));
    app.perform(window.send(&view, &[typing("l")]));
    assert_eq!(app.value(), "e\u{301}l");
    app.perform(window.send(&view, &[named(Named::Backspace)]));
    app.perform(window.send(&view, &[named(Named::Backspace)]));
    assert_eq!(app.value(), "");
}

// ---------------------------------------------------------------------------
// A secret
// ---------------------------------------------------------------------------

/// What the box of `secret` tells an operation that is in it
fn told(secret: &'static PasswordBox, shown: bool) -> Vec<String> {
    use cosmic::iced::advanced::widget::{Operation, operation};
    struct Texts(Vec<String>);
    impl Operation for Texts {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
        fn text_input(
            &mut self,
            _: Option<&Id>,
            _: Rectangle,
            state: &mut dyn operation::TextInput,
        ) {
            self.0.push(state.text().to_owned());
        }
        fn text(&mut self, _: Option<&Id>, _: Rectangle, text: &str) {
            self.0.push(text.to_owned());
        }
    }
    let view = move || page(TextEntry::secret(secret, Sent::Did).shown(shown));
    let mut window = Mounted::new(ROOM);
    let mut texts = Texts(Vec::new());
    window.operate(&view, &mut texts);
    texts.0
}

fn secret(text: &str) -> &'static PasswordBox {
    let mut password = PasswordBox::new();
    password.set(text, Caret::End);
    Box::leak(Box::new(password))
}

#[test]
fn a_secret_is_told_to_no_operation() {
    for shown in [false, true] {
        let texts = told(secret("willow"), shown);
        assert_eq!(texts.len(), 1, "one box: {texts:?}");
        assert!(!texts[0].contains("willow"), "{texts:?}");
    }
}

const PRESS: Event = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));

/// `element` by itself hears `events`, with the pointer in the box: what it keeps, what it
/// sent, and what it asks of the input method at the last of them
fn heard(
    mut element: Element<'_, Sent>,
    events: &[Event],
) -> (
    cosmic::iced::advanced::widget::Tree,
    Vec<Sent>,
    input_method::InputMethod,
) {
    use cosmic::iced::advanced::{Layout, Shell, clipboard, layout, widget::Tree};
    let renderer = crate::test_renderer::renderer();
    let mut tree = Tree::new(element.as_widget());
    let limits = layout::Limits::new(Size::ZERO, ROOM);
    let node = (element.as_widget_mut()).layout(&mut tree, &renderer, &limits);
    let (mut sent, mut asks) = (Vec::new(), input_method::InputMethod::Disabled);
    for event in events {
        let mut shell = Shell::new(&mut sent);
        element.as_widget_mut().update(
            &mut tree,
            event,
            Layout::new(&node),
            mouse::Cursor::Available(IN_BOX),
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(ROOM),
        );
        asks = shell.input_method().clone();
    }
    (tree, sent, asks)
}

fn redraws() -> Event {
    Event::Window(window::Event::RedrawRequested(Instant::now()))
}

// What is typed into a secret is not learnt, also while it is shown.
#[test]
fn an_input_method_is_told_that_a_secret_is_one() {
    use input_method::{InputMethod, Purpose};
    let hidden = TextEntry::secret(secret("willow"), Sent::Did);
    let shown = TextEntry::secret(secret("willow"), Sent::Did).shown(true);
    let open = TextEntry::new(kept(ShortTextBox::starting_with("elm")), Sent::Did);
    for (entry, is) in [
        (hidden.into(), Purpose::Secure),
        (shown.into(), Purpose::Secure),
        (open.into(), Purpose::Normal),
    ] {
        let (_, _, asks) = heard(entry, &[PRESS, redraws()]);
        let InputMethod::Enabled { purpose, .. } = asks else {
            panic!("it asks for an input method");
        };
        assert_eq!(purpose, is);
    }
}

// The focus goes to another box in the middle of a word. The input method has the word still,
// and gives all of it to the box that has the focus then: it is there once, and whole.
#[test]
fn an_unfinished_word_is_whole_in_the_box_that_the_focus_goes_to() {
    use input_method::Event::{Commit, Preedit};
    let view = || -> Element<'static, (usize, Sent)> {
        let entry = |at: usize| -> Part<'static, _> {
            let typed = kept(ShortTextBox::new());
            TextEntry::new(typed, move |action| (at, Sent::Did(action))).into()
        };
        stages(
            [] as [Part<'_, _>; 0],
            column(Kind::GroupSeparate, [entry(0), entry(1)]),
        )
        .into()
    };
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());
    window.press(&view, IN_BOX, mouse::Button::Left);
    let word = |event| Event::InputMethod(event);
    let mut sent = window.send(&view, &[word(Preedit("wil".into(), None))]);
    let second = Point::new(IN_BOX.x, IN_BOX.y + control_height() + SPACE_M);
    sent.extend(window.press(&view, second, mouse::Button::Left));
    let rest = [
        Preedit("will".into(), None),
        Preedit("".into(), None),
        Commit("willow".into()),
    ];
    sent.extend(window.send(&view, &rest.map(word)));
    let [(1, Sent::Did(Action::Edit(edit)))] = sent.as_slice() else {
        panic!("one edit, in the second box: {sent:?}");
    };
    assert_eq!(edit.with.as_str(), "willow");
}

// The box that has the focus again does not show the word as unfinished.
#[test]
fn an_unfinished_word_goes_with_the_focus() {
    use input_method::{Event::Preedit, InputMethod};
    let entry = TextEntry::new(kept(ShortTextBox::starting_with("elm")), Sent::Did);
    let word = Event::InputMethod(Preedit("wil".into(), None));
    let events = [PRESS, word, named(Named::Escape), PRESS, redraws()];
    let (_, sent, asks) = heard(entry.into(), &events);
    assert_eq!(sent, []);
    assert!(matches!(asks, InputMethod::Enabled { preedit: None, .. }));
}

// The toolkit draws an unfinished word in a box of its own. Of a hidden secret it is given
// dots, and no letter.
#[test]
fn an_unfinished_word_of_a_hidden_secret_is_dots() {
    use input_method::{Event::Preedit, InputMethod};
    for (shown, says) in [(false, "•••"), (true, "wil")] {
        let entry = TextEntry::secret(secret("elm"), Sent::Did).shown(shown);
        let word = Event::InputMethod(Preedit("wil".into(), Some(0..3)));
        let (_, _, asks) = heard(entry.into(), &[PRESS, word, redraws()]);
        let InputMethod::Enabled { preedit, .. } = asks else {
            panic!("it asks for an input method");
        };
        assert_eq!(preedit.map(|word| word.content).as_deref(), Some(says));
    }
}

// What was wrong is as wrong while the box is disabled: the words stay where they are, so
// nothing under them moves. They have no colour then, as nobody can do anything about it.
#[test]
fn a_disabled_box_keeps_the_words_of_its_status() {
    let entry = || {
        let typed = kept(ShortTextBox::starting_with("elm"));
        TextEntry::new(typed, Sent::Did)
            .helper("Its name on the chart")
            .status(Status::failure("No such tree"))
    };
    let (enabled, disabled) = (entry().said(), entry().disabled("Closed").said());
    let said = |under: &Option<Under>| under.as_ref().map(|under| under.words.clone());
    assert_eq!(said(&disabled.1).as_deref(), Some("No such tree"));
    assert_eq!(said(&enabled.1), said(&disabled.1));
    let meanings = [enabled, disabled].map(|(entry, under)| (entry.meaning.0, under));
    let meanings = meanings.map(|(own, under)| (own, under.and_then(|under| under.meaning)));
    let failure = Some(Meaning::Failure);
    assert_eq!(meanings, [(failure, failure), (None, None)]);
}

type Field = cosmic::iced::widget::text_input::State<
    <cosmic::Renderer as cosmic::iced::advanced::text::Renderer>::Paragraph,
>;

/// The text that the toolkit's field in `tree` has
fn in_the_toolkit(tree: &cosmic::iced::advanced::widget::Tree) -> String {
    let field = crate::kept::find::<Field>(tree).expect("the toolkit's field");
    cosmic::iced::advanced::widget::operation::TextInput::text(field).to_owned()
}

// The toolkit's field is handed dots, so that no copy of a hidden secret is in what it
// keeps, before an edit or after, and nothing it could write out.
#[test]
fn the_toolkit_has_no_copy_of_a_hidden_secret() {
    let entry = TextEntry::secret(secret("willow"), Sent::Did);
    let (tree, sent, _) = heard(entry.into(), &[PRESS, typing("s")]);
    let [Sent::Did(Action::Edit(edit))] = sent.as_slice() else {
        panic!("one edit: {sent:?}");
    };
    assert_eq!((edit.replaced.clone(), edit.with.as_str()), (6..6, "s"));
    let field = crate::kept::find::<Field>(&tree).expect("the toolkit's field");
    assert_eq!(in_the_toolkit(&tree), "•••••••");
    assert!(!format!("{field:?}").contains("will"), "nothing of it");
}

// A dot is a character as a person counts them, and a key takes one of those: a letter with
// its marks, or a picture of several signs.
#[test]
fn a_hidden_secret_is_counted_and_edited_by_characters() {
    const FARMER: &str = "👩\u{200d}🌾";
    let text = format!("e\u{301}日{FARMER}🇳🇴");
    let left =
        |by: usize| vec![held(keyboard::Key::Named(Named::ArrowLeft), Modifiers::empty()); by];
    let takes = |key| held(keyboard::Key::Named(key), Modifiers::empty());
    for (lefts, key, replaced, becomes, dots) in [
        (
            0,
            takes(Named::Backspace),
            3..4,
            format!("e\u{301}日{FARMER}"),
            3,
        ),
        (1, takes(Named::Backspace), 2..3, "e\u{301}日🇳🇴".into(), 3),
        (2, takes(Named::Delete), 2..3, "e\u{301}日🇳🇴".into(), 3),
        (4, takes(Named::Delete), 0..1, format!("日{FARMER}🇳🇴"), 3),
        (0, typing("é"), 4..4, format!("{text}é"), 5),
        // A mark goes to the letter before it, and is no character more
        (
            2,
            typing("\u{308}"),
            2..2,
            format!("e\u{301}日\u{308}{FARMER}🇳🇴"),
            4,
        ),
    ] {
        let mut password = PasswordBox::new();
        password.set(&text, Caret::End);
        let entry = TextEntry::secret(&password, Sent::Did);
        let events: Vec<Event> = [vec![PRESS], left(lefts), vec![key]].concat();
        let (tree, sent, _) = heard(entry.into(), &events);
        let [Sent::Did(Action::Edit(edit))] = sent.as_slice() else {
            panic!("one edit: {sent:?}");
        };
        assert_eq!(edit.replaced, replaced, "{becomes}");
        password.perform(Action::Edit(edit.clone()));
        assert_eq!(password.value(), becomes);
        assert_eq!(in_the_toolkit(&tree), "•".repeat(dots), "{becomes}");
    }
}

// ---------------------------------------------------------------------------
// What a view says of it
// ---------------------------------------------------------------------------

fn problems(part: impl Into<Part<'static, Sent>>) -> Vec<Mistake> {
    let found = super::super::part_tests::mistakes_in(part.into());
    found.into_iter().map(|(_, mistake)| mistake).collect()
}

#[test]
fn a_box_is_called_something_and_its_words_say_something() {
    let typed = kept(ShortTextBox::new());
    let entry = || TextEntry::new(typed, Sent::Did);
    let placed = entry().placeholder("server.example.org");
    assert_eq!(problems(placed), [Mistake::ControlWithNoName]);
    assert_eq!(problems(entry().called("Address")), []);
    let blank = entry().status(Status::failure(" ")).called("Address");
    assert_eq!(problems(blank), [Mistake::StatusWithNoWords]);
    let disabled = entry().disabled("").called("Address");
    assert_eq!(problems(disabled), [Mistake::DisabledWithNoReason]);
    let search = SearchBox::new(typed, "Search the tides", Sent::Did);
    assert_eq!(problems(search), []);
    let unseen = || entry().borderless_at_rest();
    let not_seen = [Mistake::EmptyBoxNotSeen];
    assert_eq!(problems(unseen().called("Comment")), not_seen);
    let blank = unseen().placeholder(" ").called("Comment");
    assert_eq!(problems(blank), not_seen);
    let placed = unseen().placeholder("Add a comment").called("Comment");
    assert_eq!(problems(placed), []);
    let words = TextEntry::new(kept(ShortTextBox::starting_with("elm")), Sent::Did);
    assert_eq!(problems(words.borderless_at_rest().called("Comment")), []);
}

// Nothing that the leaf holds beside its size changes that.
#[test]
fn a_box_is_of_one_size_whatever_is_in_it() {
    let renderer = crate::test_renderer::renderer();
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let long = "harbour ".repeat(40);
        for typed in ["", "elm", &long] {
            let typed = kept(ShortTextBox::starting_with(typed));
            let entries: [TextEntry<'_, Sent>; 4] = [
                TextEntry::new(typed, Sent::Did),
                TextEntry::new(typed, Sent::Did)
                    .icon(Icon::silent(cosmic::widget::icon::from_name(
                        "edit-clear-symbolic",
                    )))
                    .button(cross()),
                TextEntry::new(typed, Sent::Did).disabled("The harbour is closed"),
                TextEntry::new(typed, Sent::Did).status(Status::failure("No such tree")),
            ];
            for entry in entries {
                let (entry, _) = entry.said();
                assert_eq!(check::<Sent, _>(&entry, &renderer), []);
                let own = measures::ENTRY.pixels();
                for (room, wide) in [(f32::INFINITY, own), (500.0, 500.0)] {
                    let room = Size::new(room, f32::INFINITY);
                    let view = || entry.view(Level::Preferred);
                    let found = crate::layout::measure_element_in(view, &renderer, room, true);
                    assert_eq!(found, Size::new(wide, control_height()));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The look
// ---------------------------------------------------------------------------

struct Drawn(Vec<u8>);

impl Drawn {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * ROOM.width as usize + x) * 4;
        [self.0[at], self.0[at + 1], self.0[at + 2]]
    }

    /// The columns of the box's rows, within its contour, with something near `colour`
    fn columns(&self, colour: [u8; 3]) -> Vec<usize> {
        (4..ROOM.width as usize - 4)
            .filter(|x| (8..24).any(|y| near(self.at(*x, y), colour)))
            .collect()
    }
}

fn near(one: [u8; 3], other: [u8; 3]) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| one.abs_diff(other) <= 3)
}

fn rgb(colour: Color) -> [u8; 3] {
    let [r, g, b, _] = colour.into_rgba8();
    [r, g, b]
}

// Each status has its meaning's contour, two pixels of it inside the edge, and its fill, in
// both themes, whether the box has the focus or not. A disabled box has none.
#[test]
fn a_status_colours_the_contour_and_the_fill() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    for theme in [cosmic::Theme::light(), cosmic::Theme::dark()] {
        for status in [
            Status::success("It is there"),
            Status::warning("There are two"),
            Status::failure("No such tree"),
        ] {
            let page = crate::look::page(&theme);
            let tones = crate::meaning::tones(status.meaning, page, &theme);
            let app = App::new("elm");
            *app.0.status.borrow_mut() = Some(status);
            for has_focus in [false, true] {
                let mut window = match has_focus {
                    true => pressed(&app),
                    false => Mounted::new(ROOM),
                };
                window = window.under(theme.clone());
                let drawn = Drawn(window.drawn(&app.view()));
                let edge = [0, 1].map(|x| near(drawn.at(x, 16), rgb(tones.contour)));
                assert_eq!(edge, [true; 2], "{:?}", drawn.at(0, 16));
                assert!(near(drawn.at(200, 16), rgb(tones.fill)));
                assert!(!near(drawn.at(2, 16), rgb(tones.contour)));
            }
            app.0.disabled.set(true);
            let drawn = Drawn(Mounted::new(ROOM).under(theme.clone()).drawn(&app.view()));
            assert!(near(drawn.at(200, 16), rgb(page)));
        }
    }
}

// The box that has the focus waits for its window while that is behind another. The window
// says so itself, and a search box is told by it as any other.
#[test]
fn a_box_with_the_focus_waits_for_its_window() {
    use crate::look::{Look, State};
    let theme = cosmic::Theme::dark();
    let typed = kept(ShortTextBox::starting_with("elm"));
    let entry = move || page(TextEntry::new(typed, Sent::Did).called("Name"));
    let search = move || page(SearchBox::new(typed, "Search the tides", Sent::Did));
    // A box that is built, and given the focus, in a window that is behind waits too
    let mut window = Mounted::new(ROOM).under(theme.clone());
    let empty = || -> Element<'static, Sent> { cosmic::iced::widget::Space::new().into() };
    window.frame(&empty, Instant::now());
    window.send(&empty, &[Event::Window(window::Event::Unfocused)]);
    assert!(window.tab(&entry, false).is_some());
    let edge = Drawn(window.drawn(&entry)).at(0, 16);
    let waits = Look::normal().behind(true).border(&theme, State::Focused);
    assert!(near(edge, rgb(waits.color)), "{edge:?}");
    let views: [&dyn Fn() -> Element<'static, Sent>; 2] = [&entry, &search];
    for view in views {
        let mut window = Mounted::new(ROOM).under(theme.clone());
        window.press(view, IN_BOX, mouse::Button::Left);
        for (event, waits) in [
            (None, false),
            (Some(window::Event::Unfocused), true),
            (Some(window::Event::Focused), false),
        ] {
            window.send(
                view,
                &event.map(Event::Window).into_iter().collect::<Vec<_>>(),
            );
            let look = Look::normal().behind(waits);
            let contour = look.border(&theme, State::Focused).color;
            let edge = Drawn(window.drawn(view)).at(0, 16);
            assert!(near(edge, rgb(contour)), "{edge:?}, {waits}");
        }
    }
}

// The words stand where they stood as the focus comes, and a line that is longer than the
// box is moved as far as its caret needs. What is selected in it is where its words are, and
// is still there when the window goes behind another.
#[test]
fn a_selection_in_a_long_line_is_where_its_words_are() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let app = App::new(&"harbour ".repeat(12));
    let theme = cosmic::Theme::light();
    let mut window = pressed(&app).under(theme.clone());
    let view = app.view();
    window.key(&view, Named::End);
    let shift = Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::SHIFT));
    let left = held(keyboard::Key::Named(Named::ArrowLeft), Modifiers::SHIFT);
    window.send(&view, &[shift]);
    for _ in 0..8 {
        window.send(&view, std::slice::from_ref(&left));
    }
    let wide = TextStyle::Interface.width_of("harbour ");
    let end = ROOM.width - SPACE_XS;
    let accent = rgb(theme.cosmic().accent_color().into());
    let columns = Drawn(window.drawn(&view)).columns(accent);
    let (first, last) = (columns[0] as f32, columns[columns.len() - 1] as f32);
    assert!(
        (end - wide - first).abs() < 8.0,
        "from {first}, not {}",
        end - wide
    );
    assert!((last - first - wide).abs() < 3.0, "{first} to {last}");
    // There it is in the paler colour
    window.send(&view, &[Event::Window(window::Event::Unfocused)]);
    let words = theme.cosmic().on_bg_color().into();
    let (kept, _) = crate::kept::kept_selection_colours(&theme, words, crate::look::page(&theme));
    assert_eq!(Drawn(window.drawn(&view)).columns(rgb(kept)), columns);
}

// ---------------------------------------------------------------------------
// Assistive technology
// ---------------------------------------------------------------------------

#[cfg(feature = "a11y")]
mod a11y {
    use super::*;
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, layout};
    use iced_accessibility::accesskit::{self, ActionData, ActionRequest, Invalid, Node, Role};

    /// Every node of `entry`, which the view calls `Name`
    fn nodes<Held>(entry: TextEntry<'static, Sent, Held>) -> Vec<Node> {
        let renderer = crate::test_renderer::renderer();
        let (entry, _) = entry.said();
        let beside = Beside::new(Some("Name".into()), None);
        let mut element = entry.view_beside(Level::Preferred, &beside);
        let mut tree = Tree::new(element.as_widget());
        let limits = layout::Limits::new(Size::ZERO, ROOM);
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let away = mouse::Cursor::Unavailable;
        let told = (element.as_widget()).a11y_nodes(Layout::new(&node), &tree, away);
        (told.root().iter().chain(told.children()))
            .map(|node| node.node().clone())
            .collect()
    }

    #[test]
    fn it_says_what_it_is_called_what_is_in_it_and_what_stands_under_it() {
        let typed = kept(ShortTextBox::starting_with("elm"));
        let entry = || TextEntry::new(typed, Sent::Did).helper("A tree");
        let node = &nodes(entry())[0];
        assert_eq!(node.role(), Role::TextInput);
        assert_eq!((node.label(), node.value()), (Some("Name"), Some("elm")));
        assert_eq!(node.description(), Some("A tree"));
        assert_eq!(node.invalid(), None);
        assert!(node.supports_action(accesskit::Action::SetValue));
        let focus = accesskit::Action::Focus;
        assert!(!node.supports_action(focus), "it is not carried out");
        let failed = &nodes(entry().status(Status::failure("No such tree")))[0];
        assert_eq!(failed.description(), Some("No such tree"));
        assert_eq!(failed.invalid(), Some(Invalid::True));
        let disabled = &nodes(entry().disabled("The harbour is closed"))[0];
        assert!(disabled.is_disabled());
        assert!(!disabled.supports_action(accesskit::Action::SetValue));
        let said = Some("The harbour is closed\nA tree");
        assert_eq!(disabled.description(), said);
        assert_eq!(nodes(entry().button(cross())).len(), 2, "and its button");
    }

    // Hidden or shown, it says that it is a secret, and nothing of it
    #[test]
    fn it_is_never_given_a_secret() {
        for shown in [false, true] {
            let entry = TextEntry::secret(secret("willow"), Sent::Did).shown(shown);
            let nodes = nodes(entry.button(cross()));
            assert_eq!(nodes[0].role(), Role::PasswordInput);
            assert_eq!(nodes[0].value(), None);
            let written = format!("{nodes:?}");
            assert!(!written.contains("willow") && !written.contains('•'));
        }
    }

    // What it asks to have in the box is an edit, as one line
    #[test]
    fn it_can_fill_the_box() {
        let app = App::new("elm");
        let id = Id::new("name");
        let typed: &'static ShortTextBox = *app.0.typed.borrow();
        let named = id.clone();
        let view = move || page(TextEntry::new(typed, Sent::Did).id(named.clone()));
        let mut window = Mounted::new(ROOM);
        window.frame(&view, Instant::now());
        let request = ActionRequest {
            action: accesskit::Action::SetValue,
            target_tree: accesskit::TreeId::ROOT,
            target_node: accesskit::NodeId(1),
            data: Some(ActionData::Value("pine\nwillow".into())),
        };
        app.perform(window.send(&view, &[Event::A11y(id, request)]));
        assert_eq!(app.value(), "pine willow");
    }
}

// A control beside a box has the focus as Tab goes on, and the box keeps what is in it
#[test]
fn tab_goes_from_the_box_to_its_button_and_on() {
    let typed = kept(ShortTextBox::starting_with("elm"));
    let view = move || {
        let entry = TextEntry::new(typed, Sent::Did).button(cross());
        let after = blank(Id::new("after"), 40.0, 20.0, Some(Sent::Pressed));
        cosmic::iced::widget::column![page(entry.called("Name")), after]
            .height(60)
            .into()
    };
    let mut window = Mounted::new(ROOM);
    window.frame(&view, Instant::now());
    let mut at = Vec::new();
    for _ in 0..3 {
        at.push(window.tab(&view, false).map(|at| at.width));
    }
    assert_eq!(at, [Some(ROOM.width), Some(toggle_height()), Some(40.0)]);
}
