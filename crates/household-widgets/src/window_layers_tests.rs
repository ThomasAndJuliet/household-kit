// SPDX-License-Identifier: GPL-3.0-only

//! The two rules of a window's layers, for a page with a menu and a plain dialog over it
//! that has a menu too. The window is mounted, and nothing is drawn.

use super::*;
use crate::forward::InChild;
use crate::menu::{Menu, MenuItem};
use crate::window::fixture::{Mounted, blank, key_down, opener};
use cosmic::iced::Point;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::widget as native;
use cosmic::iced::window as native_window;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

const ROOM: Size = Size::new(500.0, 400.0);
const CONTROL: Size = Size::new(120.0, 40.0);

/// What the application is sent
#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// A button of the page was pressed
    Pressed,
    /// The row of the page's menu that asks something was chosen
    Ask,
    /// The dialog of this name was answered
    Answered(&'static str),
    /// The row of the dialog's menu was chosen
    Chose,
    /// Escape came to the page or the dialog, and nothing in it had taken it
    Escape(&'static str),
    Toast(crate::toasts::ToastEvent),
}
use Message::{Answered, Ask, Chose, Escape, Pressed};

/// What the window shows
#[derive(Clone, Copy)]
struct Scene {
    /// The page has its button
    has_button: bool,
    dialog: Option<&'static str>,
}

/// What the page and the dialog have heard, each by its name
type Log = Rc<RefCell<Vec<(&'static str, Event)>>>;

/// Says of each Escape that comes to it, or to what is in it, that it did, and notes
/// every event
struct Hears {
    name: &'static str,
    log: Log,
    content: Element<'static, Message>,
}

impl Widget<Message, Theme, Renderer> for Hears {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay);

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.log.borrow_mut().push((self.name, event.clone()));
        let (content, children) = (self.content.as_widget_mut(), &mut tree.children);
        content.update_in(
            children, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if is_escape(event) && !shell.is_event_captured() {
            shell.publish(Escape(self.name));
        }
    }
}

/// `key` is released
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

/// A column that fills the window, and hears Escape as `name`
fn page(
    name: &'static str,
    log: &Log,
    content: Vec<Element<'static, Message>>,
) -> Element<'static, Message> {
    let log = log.clone();
    let content = native::column(content).width(Length::Fill);
    let content = content.height(Length::Fill).into();
    Element::new(Hears { name, log, content })
}

/// The control `name`, which opens a menu of one row
fn menu(name: &'static str, row: Message) -> Element<'static, Message> {
    let source = Id::from(format!("{name}'s menu"));
    let menu = Menu::new().item(MenuItem::new("Go on", row));
    let control = opener(Id::new(name), CONTROL.width, CONTROL.height);
    crate::window::menu_button(source, menu, control)
}

fn button(name: &'static str, message: Message) -> Element<'static, Message> {
    blank(Id::new(name), CONTROL.width, CONTROL.height, Some(message))
}

/// A press on the page's button, and on what of the dialog is in the same place
const BUTTON: Point = Point::new(20.0, 20.0);
/// Where the page and the dialog have nothing
const BESIDE: Point = Point::new(480.0, 380.0);

struct App {
    window: Mounted,
    scene: Rc<RefCell<Scene>>,
    log: Log,
}

impl App {
    fn new() -> Self {
        let scene = Rc::new(RefCell::new(Scene {
            has_button: true,
            dialog: None,
        }));
        let shown = scene.clone();
        let log = Log::default();
        let notes = log.clone();
        let window = Mounted::new(ROOM).covered_by(move || {
            let name = shown.borrow().dialog?;
            // A text box answers at each Enter that comes to it, held or not
            let answer = match name {
                "rename" => native::text_input("", "oak")
                    .id(Id::new("answer"))
                    .on_input(|_| Pressed)
                    .on_submit(Answered(name))
                    .width(CONTROL.width)
                    .into(),
                _ => button("answer", Answered(name)),
            };
            let content = vec![
                answer,
                menu("choice", Chose),
                button("last", Answered(name)),
            ];
            let content = page("dialog", &notes, content);
            Some(Layer::dialog(Id::new(name), content, Id::new("answer")))
        });
        let mut app = Self { window, scene, log };
        app.frame();
        app
    }
    fn view(&self) -> impl Fn() -> Element<'static, Message> + use<> {
        let (scene, log) = (self.scene.clone(), self.log.clone());
        move || {
            let mut content = vec![menu("more", Ask)];
            if scene.borrow().has_button {
                content.insert(0, button("button", Pressed));
            }
            page("page", &log, content)
        }
    }
    /// The application does what it is sent
    fn hear(&mut self, sent: Vec<Message>) -> Vec<Message> {
        for message in &sent {
            if let Message::Toast(event) = message {
                let _ = self.window.toasts.update(event.clone());
            }
            let mut scene = self.scene.borrow_mut();
            match message {
                Ask => scene.dialog = Some("rename"),
                Answered(_) | Chose | Escape("dialog") => scene.dialog = None,
                Pressed | Escape(_) | Message::Toast(_) => {}
            }
        }
        sent
    }
    fn send(&mut self, event: Event) -> Vec<Message> {
        let sent = self.window.send(&self.view(), &[event]);
        let sent = self.hear(sent);
        self.frame();
        sent
    }
    fn frame(&mut self) {
        let sent = self.window.frame(&self.view(), Instant::now());
        assert_eq!(self.hear(sent), []);
    }
    /// `key` goes down, or is held if it `repeats`
    fn down(&mut self, key: Named, repeats: bool) -> Vec<Message> {
        let mut event = key_down(key);
        if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut event {
            *repeat = repeats;
        }
        self.send(event)
    }
    fn up(&mut self, key: Named) {
        assert_eq!(self.send(key_up(key)), []);
    }
    fn key(&mut self, key: Named) -> Vec<Message> {
        let sent = self.down(key, false);
        self.up(key);
        sent
    }
    fn ask(&mut self, dialog: Option<&'static str>) {
        self.scene.borrow_mut().dialog = dialog;
        self.frame();
    }
    fn focus(&mut self, name: &'static str) {
        let mut focus = operation::focusable::focus::<()>(Id::new(name));
        self.window.operate(&self.view(), &mut focus);
        assert_eq!(self.focused(), Some(Id::new(name)));
    }
    fn focused(&mut self) -> Option<Id> {
        let mut probe = FocusProbe::default();
        self.window.operate(&self.view(), &mut probe);
        assert_eq!(probe.focused.is_some(), probe.focused_bounds().is_some());
        probe.focused
    }
    fn has_focus(&mut self, name: &'static str) -> bool {
        self.focused() == Some(Id::new(name))
    }
    /// Whose of the page and the dialog hears `event`
    fn hears(&mut self, event: Event) -> Vec<&'static str> {
        self.log.borrow_mut().clear();
        self.window.send(&self.view(), std::slice::from_ref(&event));
        let log = self.log.borrow();
        let heard = log.iter().filter(|(_, heard)| *heard == event);
        heard.map(|(name, _)| *name).collect()
    }
    fn is_menu_open(&self) -> bool {
        self.window.open_menu().is_some()
    }
}

/// A dropdown in a dialog gives the focus back to itself, and the dialog to what had it
/// before the dialog
#[test]
fn a_menu_in_a_dialog_leaves_the_dialog_its_own_place() {
    let mut app = App::new();
    app.focus("button");
    app.ask(Some("rename"));
    assert!(app.has_focus("answer"), "the dialog has it");
    app.focus("choice");
    app.key(Named::Enter);
    assert!(app.is_menu_open());
    assert!(!app.has_focus("choice"), "the menu has it");
    app.key(Named::Escape);
    assert!(!app.is_menu_open());
    assert!(app.has_focus("choice"));
    app.ask(None);
    assert!(app.has_focus("button"));
}

/// The dialog closes with a menu over it that hangs from it: by a row of the menu, in one
/// view with the menu, or by itself, and the menu then follows. The focus goes to where
/// it was before both
#[test]
fn a_dialog_that_closes_with_its_menu_gives_the_focus_back() {
    for by_a_row in [true, false] {
        let mut app = App::new();
        app.focus("button");
        app.ask(Some("rename"));
        app.focus("choice");
        app.key(Named::Enter);
        assert!(app.is_menu_open());
        if by_a_row {
            assert_eq!(app.key(Named::Enter), [Chose]);
        } else {
            app.ask(None);
            app.frame();
        }
        assert!(!app.is_menu_open());
        assert!(app.has_focus("button"), "{by_a_row}");
    }
}

/// The menu closes and the dialog opens in one view. What the menu would give the focus
/// back to is the dialog's place
#[test]
fn a_dialog_opened_from_a_menu_returns_to_what_opened_the_menu() {
    let mut app = App::new();
    app.focus("more");
    app.key(Named::Enter);
    assert!(app.is_menu_open());
    assert_eq!(app.key(Named::Enter), [Ask]);
    assert!(!app.is_menu_open());
    assert!(app.has_focus("answer"));
    assert_eq!(app.key(Named::Enter), [Answered("rename")]);
    assert!(app.has_focus("more"));
}

/// The button that had the focus is gone when the dialog closes: nothing has it
#[test]
fn nothing_has_the_focus_where_the_place_has_gone() {
    let mut app = App::new();
    app.focus("button");
    app.ask(Some("rename"));
    app.scene.borrow_mut().has_button = false;
    app.ask(None);
    assert_eq!(app.focused(), None);
    app.focus("more");
}

/// A question takes the place of another. It begins afresh, and returns to where the
/// first would have
#[test]
fn a_dialog_in_place_of_another_keeps_its_place() {
    let mut app = App::new();
    app.focus("button");
    app.ask(Some("rename"));
    app.focus("last");
    app.ask(Some("delete"));
    assert!(app.has_focus("answer"));
    app.ask(None);
    assert!(app.has_focus("button"));
}

/// The application opens a dialog by itself while a menu of the page is open. The menu,
/// whose control is covered, closes and leaves the focus in the dialog, which returns to
/// where the menu would have
#[test]
fn a_dialog_that_opens_under_a_menu_takes_over_its_place() {
    let mut app = App::new();
    app.focus("more");
    app.key(Named::Enter);
    app.ask(Some("rename"));
    app.frame();
    assert!(!app.is_menu_open());
    assert!(app.has_focus("answer"));
    app.ask(None);
    assert!(app.has_focus("more"));
}

/// Escape held closes one layer, however long: first the menu, then the dialog, and
/// only then it comes to the page
#[test]
fn escape_held_closes_one_layer() {
    let mut app = App::new();
    app.ask(Some("rename"));
    app.focus("choice");
    app.key(Named::Enter);
    let held = |app: &mut App| -> Vec<Message> {
        let sent = (0..3).flat_map(|_| app.down(Named::Escape, true));
        sent.collect()
    };
    assert_eq!(app.down(Named::Escape, false), []);
    assert!(!app.is_menu_open());
    assert_eq!(held(&mut app), []);
    app.up(Named::Escape);
    assert_eq!(app.down(Named::Escape, false), [Escape("dialog")]);
    assert_eq!(held(&mut app), []);
    app.up(Named::Escape);
    assert_eq!(app.down(Named::Escape, false), [Escape("page")]);
    let page = [Escape("page"), Escape("page"), Escape("page")];
    assert_eq!(held(&mut app), page, "no layer closed: it is the page's");
}

/// Escape held in a submenu closes that, and the menu it is in stays
#[test]
fn escape_held_in_a_submenu_closes_the_submenu() {
    let view = || -> Element<'static, Message> {
        let others = Menu::new().item(MenuItem::new("Oak", Chose));
        let menu = Menu::new().folder("Others", others);
        let control = opener(Id::new("trees"), CONTROL.width, CONTROL.height);
        crate::window::menu_button("trees' menu", menu, control)
    };
    let mut window = Mounted::new(ROOM);
    window.tab(&view, false);
    window.key(&view, Named::Enter);
    window.key(&view, Named::ArrowRight);
    let mut held = key_down(Named::Escape);
    window.send(&view, &[held.clone()]);
    window.frame(&view, Instant::now());
    assert!(window.open_menu().is_some(), "the submenu alone has closed");
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut held {
        *repeat = true;
    }
    for _ in 0..3 {
        window.send(&view, &[held.clone()]);
        window.frame(&view, Instant::now());
    }
    assert!(window.open_menu().is_some());
    window.key(&view, Named::Escape);
    assert!(window.open_menu().is_none());
}

/// Enter held on the row that opens a dialog does not answer it
#[test]
fn enter_held_on_a_row_does_not_answer_what_it_opens() {
    let mut app = App::new();
    app.focus("more");
    app.key(Named::Enter);
    assert_eq!(app.down(Named::Enter, false), [Ask]);
    for _ in 0..3 {
        assert_eq!(app.down(Named::Enter, true), []);
        assert!(app.has_focus("answer"));
    }
    // Another key meanwhile is the dialog's
    app.key(Named::F5);
    assert_eq!(app.down(Named::Enter, true), []);
    app.up(Named::Enter);
    assert_eq!(app.key(Named::Enter), [Answered("rename")]);
}

/// A window that loses the keyboard is not told that a key is released. What comes once
/// it has it back is not the window's
#[test]
fn a_held_key_is_forgotten_as_the_window_loses_the_keyboard() {
    let mut app = App::new();
    app.ask(Some("delete"));
    assert_eq!(app.down(Named::Escape, false), [Escape("dialog")]);
    assert_eq!(app.down(Named::Escape, true), []);
    app.send(Event::Window(native_window::Event::Unfocused));
    app.send(Event::Window(native_window::Event::Focused));
    assert_eq!(app.down(Named::Escape, true), [Escape("page")]);
}

/// A press on what a dialog covers does nothing, and one that began before it opened
/// ends. With the dialog gone the page is as it was
#[test]
fn what_a_dialog_covers_is_not_pressed() {
    let left = mouse::Button::Left;
    let mut app = App::new();
    let view = app.view();
    app.window.point(&view, BUTTON);
    app.send(Event::Mouse(mouse::Event::ButtonPressed(left)));
    app.ask(Some("delete"));
    let release = || Event::Mouse(mouse::Event::ButtonReleased(left));
    assert_eq!(app.send(release()), []);
    app.ask(None);
    assert_eq!(app.send(release()), [], "that press is over");
    app.ask(Some("delete"));
    assert_eq!(app.window.press(&view, BESIDE, left), []);
    let sent = app.window.press(&view, BUTTON, left);
    assert_eq!(sent, [Answered("delete")], "the dialog's, not the page's");
    app.ask(None);
    assert_eq!(app.window.press(&view, BUTTON, left), [Pressed]);
}

/// Who hears that a key is released: whoever could hear it go down, and never what has
/// opened or come back since
#[test]
fn a_key_is_released_for_those_that_were_there_as_it_went_down() {
    let mut app = App::new();
    assert_eq!(app.hears(key_down(Named::F5)), ["page"]);
    assert_eq!(app.hears(key_up(Named::F5)), ["page"]);
    // The dialog opens while it is down
    app.down(Named::F5, false);
    app.ask(Some("delete"));
    assert_eq!(app.hears(key_up(Named::F5)), ["page"]);
    assert_eq!(app.hears(key_down(Named::F5)), ["dialog"]);
    assert_eq!(app.hears(key_up(Named::F5)), ["dialog"]);
    // The dialog closes by it
    assert_eq!(app.down(Named::Enter, false), [Answered("delete")]);
    let nobody: [&str; 0] = [];
    assert_eq!(app.hears(key_up(Named::Enter)), nobody);
    // A menu of the page opens by it
    app.focus("more");
    app.down(Named::Enter, false);
    assert!(app.is_menu_open());
    assert_eq!(app.hears(key_up(Named::Enter)), ["page"]);
    app.down(Named::Escape, false);
    assert!(!app.is_menu_open());
    assert_eq!(app.hears(key_up(Named::Escape)), nobody);
}

/// A key is held while two layers open or close. Its release goes to who was given it as
/// it went down, and to nobody else
#[test]
fn a_release_goes_to_who_heard_the_key_go_down() {
    let nobody: [&str; 0] = [];
    let mut app = App::new();
    let view = app.view();
    // A menu of the page opens and closes by the pointer
    let more = Point::new(20.0, CONTROL.height + 20.0);
    app.down(Named::Shift, false);
    app.window.press(&view, more, mouse::Button::Left);
    assert!(app.is_menu_open());
    app.window.press(&view, BESIDE, mouse::Button::Left);
    app.frame();
    assert!(!app.is_menu_open());
    assert_eq!(app.hears(key_up(Named::Shift)), ["page"]);
    // A menu of the dialog opens by the key
    app.ask(Some("rename"));
    app.focus("choice");
    app.down(Named::Enter, false);
    assert!(app.is_menu_open());
    assert_eq!(app.hears(key_up(Named::Enter)), ["dialog"]);
    // A key that the menu leaves to what is under it
    app.down(Named::F5, false);
    app.key(Named::Escape);
    assert!(!app.is_menu_open());
    assert_eq!(app.hears(key_up(Named::F5)), ["dialog"]);
    // Who heard it has gone
    app.down(Named::F5, false);
    app.ask(None);
    assert_eq!(app.hears(key_up(Named::F5)), nobody);
}

/// What nobody in the dialog takes goes neither to the page nor to the application, also
/// where the page has an input that takes what the window leaves. Tab goes on, as
/// the toolkit moves the focus by it
#[test]
fn a_key_that_a_dialog_does_not_use_reaches_nobody() {
    let with = |of: Named, name: Option<&str>, held: keyboard::Modifiers| {
        let mut event = key_down(of);
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = &mut event {
            *modifiers = held;
            if let Some(name) = name {
                *key = keyboard::Key::Character(name.into());
            }
        }
        event
    };
    let none = keyboard::Modifiers::default();
    let keys = [
        with(Named::F1, Some("w"), none),
        with(Named::F1, Some("w"), keyboard::Modifiers::CTRL),
        with(Named::F11, None, none),
        with(Named::Delete, None, none),
        with(Named::Tab, None, keyboard::Modifiers::CTRL),
    ];
    for is_protected in [false, true] {
        let mut app = App::new();
        if is_protected {
            app.window = app.window.protected();
        }
        let view = app.view();
        for key in &keys {
            assert!(app.window.leaves(&view, key.clone()), "{key:?}");
            app.ask(Some("delete"));
            // The dialog hears it, and the page does not
            app.window.send(&view, &[key_up(Named::F1)]);
            assert_eq!(app.hears(key.clone()), ["dialog"]);
            assert!(!app.window.leaves(&view, key.clone()), "{key:?}");
            app.ask(None);
        }
        app.ask(Some("delete"));
        assert!(app.window.leaves(&view, key_down(Named::Tab)));
        let shift = with(Named::Tab, None, keyboard::Modifiers::SHIFT);
        assert!(app.window.leaves(&view, shift));
    }
}

/// Escape is released and goes down again before the window has got to either: the menu
/// closes, and the page hears nothing of it while it is held
#[test]
fn a_key_pressed_twice_at_once_is_still_the_windows_while_it_is_held() {
    let mut app = App::new();
    let view = app.view();
    app.down(Named::Escape, false);
    let more = Point::new(20.0, CONTROL.height + 20.0);
    app.window.press(&view, more, mouse::Button::Left);
    assert!(app.is_menu_open());
    let both = [key_up(Named::Escape), key_down(Named::Escape)];
    assert_eq!(app.window.send_at_once(&view, &both), []);
    app.frame();
    assert!(!app.is_menu_open());
    for _ in 0..3 {
        assert_eq!(app.down(Named::Escape, true), []);
    }
    app.up(Named::Escape);
    assert_eq!(app.down(Named::Escape, false), [Escape("page")]);
}

/// Shift is released while a letter is held, which is another letter from then on and
/// the same key
#[test]
fn a_held_key_is_the_windows_whatever_it_gives() {
    let letter = |letter: &str, repeats: bool| {
        let mut event = key_down(Named::F5);
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, repeat, .. }) = &mut event {
            *key = keyboard::Key::Character(letter.into());
            *repeat = repeats;
        }
        event
    };
    let mut app = App::new();
    assert_eq!(app.hears(letter("A", false)), ["page"]);
    app.ask(Some("delete"));
    let nobody: [&str; 0] = [];
    assert_eq!(app.hears(letter("A", true)), nobody);
    assert_eq!(app.hears(letter("a", true)), nobody);
    assert_eq!(app.hears(letter("a", false)), ["dialog"]);
}

/// The page began a drag, was dropped something on, or had a word half written as the
/// dialog opened. It hears how that ends, and of no new one
#[test]
fn what_a_dialog_covers_hears_the_end_of_what_began_in_it() {
    let source = |event| Event::Dnd(DndEvent::Source(event));
    let offer = |event| Event::Dnd(DndEvent::Offer(Some(7), event));
    let file = || vec![std::path::PathBuf::from("harbour.txt")];
    let data = OfferEvent::Data {
        data: vec![1],
        mime_type: "text/plain".into(),
    };
    let ends = [
        source(SourceEvent::Finished),
        source(SourceEvent::Cancelled),
        offer(OfferEvent::Leave),
        offer(OfferEvent::LeaveDestination),
        offer(data),
        Event::InputMethod(input_method::Event::Closed),
        Event::Window(native_window::Event::FilesHoveredLeft),
    ];
    let begins = [
        offer(OfferEvent::Motion { x: 9.0, y: 9.0 }),
        offer(OfferEvent::Drop),
        Event::InputMethod(input_method::Event::Opened),
        Event::Window(native_window::Event::FileHovered(file())),
        Event::Window(native_window::Event::FileDropped(file())),
    ];
    let mut app = App::new();
    app.ask(Some("delete"));
    for event in ends {
        let heard = app.hears(event.clone());
        assert_eq!(heard, ["dialog", "page"], "{event:?}");
    }
    for event in begins {
        assert_eq!(app.hears(event.clone()), ["dialog"], "{event:?}");
    }
}

/// A control that nobody gave a name
#[derive(Default)]
struct Nameless(bool);

impl operation::Focusable for Nameless {
    fn is_focused(&self) -> bool {
        self.0
    }
    fn focus(&mut self) {
        self.0 = true;
    }
    fn unfocus(&mut self) {
        self.0 = false;
    }
}

struct NamelessControl;

impl Widget<Message, Theme, Renderer> for NamelessControl {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Nameless>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Nameless::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(CONTROL)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<Nameless>();
        operation.focusable(None, layout.bounds(), state);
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
}

/// A dialog of three controls, the second without a name
fn with_a_nameless_one() -> Option<Layer<'static, Message>> {
    let nameless = Element::new(NamelessControl);
    let content = vec![button("first", Chose), nameless, button("last", Chose)];
    let content = page("dialog", &Log::default(), content);
    let begins_at = Id::new("first");
    Some(Layer::dialog(Id::new("elms"), content, begins_at))
}

/// Tab goes on past a control without a name, as it does on a page
#[test]
fn a_control_without_a_name_can_have_the_focus_in_a_dialog() {
    let view = || page("page", &Log::default(), Vec::new());
    let mut window = Mounted::new(ROOM).covered_by(with_a_nameless_one);
    window.frame(&view, Instant::now());
    for at in [1.0, 2.0, 0.0] {
        let focused = window.tab(&view, false).expect("one has the focus");
        assert_eq!(focused.y, at * CONTROL.height);
    }
}

/// How far the scroller that is gone through last is moved
struct Moved(f32);

crate::focus::leaves_the_focus!(Moved);
impl crate::focus::LeavesTheFocus for Moved {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        moved: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.0 = moved.y;
    }
}

/// A list is in a dialog, and a person goes from the button in its first row on to the
/// one after the list, scrolls the list away and goes back. It is shown again: the
/// dialog has the focus itself, and the list has not lent it to anyone
#[test]
fn a_list_in_a_dialog_shows_the_control_that_is_gone_back_to() {
    use crate::view::{ColumnWidth, column, list, measures, stages};
    use crate::view::{Group, IntoPart, Label, Leaf, Level, ListState, Part, Value};
    #[derive(Value)]
    struct Button;
    impl<'a> Leaf<'a, Message> for Button {
        fn view(&self, _: Level) -> Element<'a, Message> {
            button("row", Chose)
        }
    }
    #[derive(Value)]
    struct After;
    impl<'a> Leaf<'a, Message> for After {
        fn view(&self, _: Level) -> Element<'a, Message> {
            button("after", Chose)
        }
    }
    let state: &'static ListState = Box::leak(Box::default());
    let view = || page("page", &Log::default(), Vec::new());
    let mut window = Mounted::new(ROOM).covered_by(move || {
        let list =
            list(state, |_| Pressed).groups([Group::new(crate::view::Kind::RowList, "elms")
                .items(
                    0..40,
                    |at: &usize| at.to_string(),
                    |at| match at {
                        0 => Button.into_part(),
                        _ => Label::new("elm").into_part(),
                    },
                )]);
        let list = list.in_one_column(ColumnWidth::between(measures::LABEL, measures::SEARCH));
        let content = column(
            crate::view::Kind::GroupRelated,
            [list.grows(), After.into_part()],
        );
        let content = stages(Vec::<Part<'static, Message>>::new(), content);
        let begins_at = Id::new("after");
        Some(Layer::dialog(Id::new("elms"), content.into(), begins_at))
    });
    let moved = |window: &mut Mounted| {
        window.frame(&view, Instant::now());
        let mut moved = Moved(f32::NAN);
        window.operate(&view, &mut moved);
        moved.0
    };
    let focused = |window: &mut Mounted| {
        let mut probe = FocusProbe::default();
        window.operate(&view, &mut probe);
        probe.focused
    };
    assert_eq!(moved(&mut window), 0.0);
    assert_eq!(focused(&mut window), Some(Id::new("after")));
    window.tab(&view, true);
    assert_eq!(moved(&mut window), 0.0);
    assert_eq!(focused(&mut window), Some(Id::new("row")));
    window.tab(&view, false);
    assert_eq!(moved(&mut window), 0.0);
    assert_eq!(focused(&mut window), Some(Id::new("after")));
    window.point(&view, BUTTON);
    let delta = mouse::ScrollDelta::Pixels { x: 0.0, y: -200.0 };
    window.send(
        &view,
        &[Event::Mouse(mouse::Event::WheelScrolled { delta })],
    );
    assert_eq!(moved(&mut window), 200.0);
    window.tab(&view, true);
    let after = moved(&mut window);
    assert_eq!(focused(&mut window), Some(Id::new("row")));
    assert_eq!(after, 0.0, "it is in view");
}

/// While a dialog is open the application scrolls the page as ever. What asks for the
/// focus finds the dialog's controls alone
#[test]
fn an_operation_goes_through_what_a_dialog_covers_and_not_for_the_focus() {
    use cosmic::iced::widget::scrollable::AbsoluteOffset;
    let view = || -> Element<'static, Message> {
        let rows = native::column((0..20).map(|_| button("row", Pressed)));
        let list = native::scrollable(rows).id(Id::new("list"));
        crate::scroll::Follows::new(list.into()).into()
    };
    let is_open = Rc::new(RefCell::new(true));
    let open = is_open.clone();
    let mut window = Mounted::new(ROOM).covered_by(move || {
        let content = vec![button("answer", Chose), button("last", Chose)];
        let content = page("dialog", &Log::default(), content);
        let begins_at = Id::new("answer");
        let dialog = Layer::dialog(Id::new("rename"), content, begins_at);
        open.borrow().then_some(dialog)
    });
    window.frame(&view, Instant::now());
    let list = |window: &mut Mounted| {
        let mut probe = crate::focus::ScrollProbe::new(Id::new("list"), None);
        window.operate(&view, &mut probe);
        let (_, _, moved) = probe.found.expect("the list is gone through");
        moved.y
    };
    assert_eq!(list(&mut window), 0.0);
    let to = AbsoluteOffset {
        x: None,
        y: Some(150.0),
    };
    let mut scroll = operation::scrollable::scroll_to::<()>(Id::new("list"), to);
    window.operate(&view, &mut scroll);
    assert_eq!(list(&mut window), 150.0);
    let focused = |window: &mut Mounted| {
        let mut probe = FocusProbe::default();
        window.operate(&view, &mut probe);
        assert_eq!(probe.ids, [Id::new("answer"), Id::new("last")]);
        probe.focused
    };
    let mut on_the_page = operation::focusable::focus::<()>(Id::new("row"));
    window.operate(&view, &mut on_the_page);
    for name in ["answer", "last", "answer"] {
        assert_eq!(focused(&mut window), Some(Id::new(name)));
        window.tab(&view, false);
    }
    *is_open.borrow_mut() = false;
    window.frame(&view, Instant::now());
    assert_eq!(list(&mut window), 150.0, "it is where it was put");
}

/// Enter that undid something is held on. What has the focus back is not given it
#[test]
fn a_key_held_on_a_toast_is_not_for_what_has_the_focus_back() {
    let mut app = App::new();
    app.window = app.window.toasting(Message::Toast);
    app.window.toasts.done("Felled the elm", Some("elm"));
    app.frame();
    app.focus("more");
    app.window.tab(&app.view(), false);
    assert!(!app.has_focus("more"));
    let sent = app.down(Named::Enter, false);
    assert!(matches!(sent[..], [Message::Toast(_)]), "{sent:?}");
    assert!(app.has_focus("more"));
    let mut held = key_down(Named::Enter);
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut held {
        *repeat = true;
    }
    assert_eq!(app.hears(held), [""; 0]);
    app.up(Named::Enter);
    assert_eq!(app.hears(key_down(Named::Enter)), ["page"]);
}

/// An application that says its toasts only where there are some: a dialog that is open as
/// the first comes is the same dialog
#[test]
fn a_dialog_stays_as_it_is_where_toasts_come_under_it() {
    let view = || page("page", &Log::default(), Vec::new());
    let mut window = Mounted::new(ROOM).covered_by(with_a_nameless_one);
    window.frame(&view, Instant::now());
    // What has a name keeps what it knows wherever its tree is. This one has none
    window.tab(&view, false);
    let mut window = window.toasting(Message::Toast);
    window.toasts.done("Felled the elm", Some("elm"));
    window.frame(&view, Instant::now());
    let mut probe = FocusProbe::default();
    window.operate(&view, &mut probe);
    let focused = probe.focused_bounds().expect("it has the focus still");
    assert_eq!(focused.y, CONTROL.height);
}

#[test]
fn a_layer_said_twice_is_there_once() {
    let toasts = |name| Layer::toasts(button(name, Pressed));
    let root = host(button("view", Pressed));
    let root = root
        .over(Some(toasts("first")))
        .over(Some(toasts("second")));
    assert_eq!(root.layers.len(), 2);
    let content = root
        .layers
        .last()
        .map(|layer| layer.content.as_widget().id());
    assert_eq!(content.flatten(), Some(Id::new("second")));
}

/// A window behind another holds back `KeyPressed` (buttons, Menu key, Escape,
/// and open overlays) and draws no focus outline, while letting input-method
/// commits and preedits pass and keeping `Keys::passed` in step. A freshly
/// opened window starts behind until `Focused` arrives, matching `Presence`.
#[test]
fn a_window_behind_hears_no_keyboard_input() {
    let mut app = App::new();
    let log = app.log.clone();
    let with_context = move || {
        let ctx_menu = Menu::new().item(MenuItem::new("Go on", Ask));
        let content = vec![
            button("button", Pressed),
            crate::window::context_menu(Id::new("ctx"), ctx_menu, button("ctx-btn", Pressed)),
            menu("more", Ask),
        ];
        page("page", &log, content)
    };
    app.window.frame(&with_context, Instant::now());
    let focus = |window: &mut Mounted, name: &'static str| {
        let mut op = operation::focusable::focus::<()>(Id::new(name));
        window.operate(&with_context, &mut op);
    };
    focus(&mut app.window, "ctx-btn");
    app.window.send(
        &with_context,
        &[Event::Window(native_window::Event::Unfocused)],
    );
    let behind_drawn = app.window.drawn(&with_context);
    let behind_enter = app.window.send(&with_context, &[key_down(Named::Enter)]);
    let behind_escape = app.window.send(&with_context, &[key_down(Named::Escape)]);
    let _ = app
        .window
        .send(&with_context, &[key_down(Named::ContextMenu)]);
    app.window.frame(&with_context, Instant::now());
    let behind_menu_opened = app.window.open_menu().is_some();
    assert_eq!(
        (behind_enter, behind_escape, behind_menu_opened),
        (Vec::new(), Vec::new(), false),
        "Enter, Escape and Menu key must all be held back while behind"
    );
    // Input-method text already composed passes even while the window is behind.
    let commit = Event::InputMethod(input_method::Event::Commit("oak".into()));
    let preedit = Event::InputMethod(input_method::Event::Preedit("o".into(), None));
    for ime in [commit, preedit] {
        app.log.borrow_mut().clear();
        app.window.send(&with_context, std::slice::from_ref(&ime));
        assert!(
            app.log.borrow().iter().any(|(_, e)| *e == ime),
            "IME event should pass while behind: {ime:?}"
        );
    }

    // Back in front: outline returns, and Enter, Menu key and Escape all act
    // (proving each check above fails without the gate).
    app.window.send(
        &with_context,
        &[Event::Window(native_window::Event::Focused)],
    );
    assert_ne!(
        behind_drawn,
        app.window.drawn(&with_context),
        "outline returns when window regains keyboard"
    );
    assert_eq!(
        app.window.send(&with_context, &[key_down(Named::Enter)]),
        [Pressed]
    );
    assert_eq!(
        app.window.send(&with_context, &[key_down(Named::Escape)]),
        [Escape("page")]
    );
    app.window
        .send(&with_context, &[key_down(Named::ContextMenu)]);
    app.window.frame(&with_context, Instant::now());
    assert!(
        app.window.open_menu().is_some(),
        "Menu key opens context menu when in front"
    );

    // With an overlay (open menu) present, a key pressed BEFORE Unfocused in
    // one batch was pressed while in front and must not be dropped at the root.
    let f5 = key_down(Named::F5);
    app.log.borrow_mut().clear();
    let _ = app.window.send_at_once(
        &with_context,
        &[f5.clone(), Event::Window(native_window::Event::Unfocused)],
    );
    assert!(
        app.log.borrow().iter().any(|(_, e)| *e == f5),
        "key pressed before Unfocused in one batch must reach the root"
    );
    app.window.frame(&with_context, Instant::now());
    assert!(app.window.open_menu().is_none());
    app.window.send(
        &with_context,
        &[Event::Window(native_window::Event::Focused)],
    );
    app.window.frame(&with_context, Instant::now());
    focus(&mut app.window, "ctx-btn");
    app.window
        .send(&with_context, &[key_down(Named::ContextMenu)]);
    app.window.frame(&with_context, Instant::now());
    assert!(app.window.open_menu().is_some());

    // With an overlay (open menu) present, Unfocused followed by keys in one
    // batch must neither activate the overlay nor desync `Keys::passed`.
    let batch = [
        Event::Window(native_window::Event::Unfocused),
        key_down(Named::F5),
        key_down(Named::Enter),
    ];
    assert_eq!(app.window.send_at_once(&with_context, &batch), []);
    app.window.frame(&with_context, Instant::now());
    assert!(app.window.open_menu().is_none());
    app.window.send(
        &with_context,
        &[Event::Window(native_window::Event::Focused)],
    );
    app.window.frame(&with_context, Instant::now());
    focus(&mut app.window, "button");
    assert_eq!(
        app.window.send(&with_context, &[key_down(Named::Enter)]),
        [Pressed]
    );

    // A brand-new WindowUi (never sent Focused) starts behind, matching Presence.
    let fresh = crate::window::WindowUi::<crate::window::fixture::NoMenus>::new(
        crate::window::fixture::icon,
    );
    let mut renderer = crate::test_renderer::renderer();
    let mut cache = Some(cosmic::iced::runtime::user_interface::Cache::default());
    {
        let root = fresh.mount(button("b", Pressed), Vec::new(), |m| m);
        let mut ui = cosmic::iced::runtime::UserInterface::build(
            root,
            ROOM,
            cache.take().unwrap_or_default(),
            &mut renderer,
        );
        let mut focus_b = operation::focusable::focus::<()>(Id::new("b"));
        ui.operate(&renderer, &mut focus_b);
        cache = Some(ui.into_cache());
    }
    let mut step = |events: &[Event]| -> Vec<Message> {
        let root = fresh.mount(button("b", Pressed), Vec::new(), |m| m);
        let mut ui = cosmic::iced::runtime::UserInterface::build(
            root,
            ROOM,
            cache.take().unwrap_or_default(),
            &mut renderer,
        );
        let mut sent = Vec::new();
        let _ = ui.update(
            events,
            mouse::Cursor::Unavailable,
            &mut renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut sent,
        );
        cache = Some(ui.into_cache());
        sent.into_iter()
            .filter_map(|e| match e {
                crate::window::UiEvent::Application(m) => Some(m),
                crate::window::UiEvent::Internal(_) => None,
            })
            .collect()
    };
    assert_eq!(step(&[key_down(Named::Enter)]), [], "starts behind");
    assert_eq!(step(&[Event::Window(native_window::Event::Focused)]), []);
    assert_eq!(
        step(&[key_down(Named::Enter)]),
        [Pressed],
        "hears keys once Focused"
    );
}
