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
}
use Message::{Answered, Ask, Chose, Escape, Pressed};

/// What the window shows
#[derive(Clone, Copy)]
struct Scene {
    /// The page has its button
    has_button: bool,
    dialog: Option<&'static str>,
}

/// Says of each Escape that comes to it, or to what is in it, that it did
struct Hears {
    name: &'static str,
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
        let (content, children) = (self.content.as_widget_mut(), &mut tree.children);
        content.update_in(
            children, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if is_escape(event) && !shell.is_event_captured() {
            shell.publish(Escape(self.name));
        }
    }
}

/// A column that fills the window, and hears Escape as `name`
fn page(name: &'static str, content: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    let content = native::column(content).width(Length::Fill);
    let content = content.height(Length::Fill).into();
    Element::new(Hears { name, content })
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
}

impl App {
    fn new() -> Self {
        let scene = Rc::new(RefCell::new(Scene {
            has_button: true,
            dialog: None,
        }));
        let shown = scene.clone();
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
            let content = page("dialog", content);
            Some(Layer::dialog(
                Id::new(name),
                content,
                Some(Id::new("answer")),
            ))
        });
        let mut app = Self { window, scene };
        app.frame();
        app
    }
    fn view(&self) -> impl Fn() -> Element<'static, Message> + use<> {
        let scene = self.scene.clone();
        move || {
            let mut content = vec![menu("more", Ask)];
            if scene.borrow().has_button {
                content.insert(0, button("button", Pressed));
            }
            page("page", content)
        }
    }
    /// The application does what it is sent
    fn hear(&mut self, sent: Vec<Message>) -> Vec<Message> {
        for message in &sent {
            let mut scene = self.scene.borrow_mut();
            match message {
                Ask => scene.dialog = Some("rename"),
                Answered(_) | Chose | Escape("dialog") => scene.dialog = None,
                Pressed | Escape(_) => {}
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
        let event = Event::Keyboard(keyboard::Event::KeyReleased {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
        });
        assert_eq!(self.send(event), []);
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
