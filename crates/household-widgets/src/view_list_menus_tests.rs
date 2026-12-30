// SPDX-License-Identifier: GPL-3.0-only

//! A list whose items have menus, under a window's owner: an open menu has the
//! focus, and the list neither moves for it nor forgets what had it.

use super::*;
use crate::menu::MenuItem;
use crate::window::fixture::{Mounted, key_down};
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::keyboard::key::Named;
use std::cell::RefCell;
use std::sync::LazyLock;

const LEFT: mouse::Button = mouse::Button::Left;
const RIGHT: mouse::Button = mouse::Button::Right;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Trees(ListAction),
    Typed(String),
    Copy,
}

/// A box to write in, which is found by the name it has for its id.
#[derive(Clone, Value)]
struct Note(String);

impl<'a> Leaf<'a, Message> for Note {
    fn view(&self, _: Level) -> Element<'a, Message> {
        cosmic::iced::widget::text_input("", "abc")
            .id(Id::new(self.0.clone()))
            .on_input(Message::Typed)
            .width(120)
            .into()
    }
}

/// A list of 300 trees, each with a box to write in, a menu, and a button that
/// opens it. Under the list is one more box, `outside`.
fn trees(state: &ListState, has_rows: bool) -> Element<'static, Message> {
    let list = list(state, Message::Trees);
    let tree = |name: &String| {
        let more = MenuButton::more(format!("More about {name}"));
        let parts = [
            Note(name.clone()).into(),
            block(60.0, 60.0).into(),
            more.into(),
        ];
        row(Kind::GroupRelated, parts).menu(Menu::new().item(MenuItem::new("Copy", Message::Copy)))
    };
    static NAMES: LazyLock<Vector<String>> =
        LazyLock::new(|| (0..300).map(|at| format!("tree-{at}")).collect());
    let wood = Group::new(Kind::SettingsSection, "wood");
    let wood = if has_rows {
        wood.rows(Rows::of(&NAMES, String::clone), tree)
    } else {
        wood.items(&*NAMES, |name| (*name).clone(), tree)
    };
    let trees = list.groups([wood]);
    let trees = trees.in_one_column(ColumnWidth::between(LEAST, TREES));
    let parts: [Part<'_, Message>; 2] = [trees.grows().into(), Note("outside".into()).into()];
    let all = column(Kind::GroupSeparate, parts);
    stages([] as [Part<'_, Message>; 0], all).into()
}

/// The boxes of the controls in the window, as they are seen, and which has the
/// focus.
#[derive(Default)]
struct Stops {
    all: Vec<(Option<Id>, Rectangle)>,
    focused: Option<usize>,
    /// The list's view, and how far down it is scrolled.
    view: Rectangle,
    top: f32,
}

impl Operation for Stops {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        at: cosmic::iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        (self.view, self.top) = (bounds, at.y);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.focused = Some(self.all.len());
        }
        self.all.push((id.cloned(), bounds));
    }
}

struct Trees {
    state: Rc<RefCell<ListState>>,
    has_rows: bool,
    window: Mounted,
}

impl Trees {
    fn new(has_rows: bool) -> Self {
        let mut trees = Self {
            state: Rc::new(RefCell::new(ListState::new())),
            has_rows,
            window: Mounted::new(ROOM),
        };
        trees.does(|_, _| Vec::new());
        trees
    }

    /// Do this in the window, take in what the list says, and draw the window
    /// until it says nothing more. The answer is what else was sent.
    fn does(
        &mut self,
        what: impl FnOnce(&mut Mounted, &dyn Fn() -> Element<'static, Message>) -> Vec<Message>,
    ) -> Vec<Message> {
        let (state, has_rows) = (self.state.clone(), self.has_rows);
        let view = move || trees(&state.borrow(), has_rows);
        let mut others = Vec::new();
        let mut sent = what(&mut self.window, &view);
        for _ in 0..50 {
            for message in std::mem::take(&mut sent) {
                match message {
                    Message::Trees(action) => {
                        drop(self.state.borrow_mut().update::<Message>(action));
                    }
                    other => others.push(other),
                }
            }
            sent = self.window.frame(&view, Instant::now());
            if sent.is_empty() {
                return others;
            }
        }
        panic!("a view that is drawn goes on sending");
    }

    fn stops(&mut self) -> Stops {
        let mut stops = Stops::default();
        self.does(|window, view| {
            window.operate(view, &mut stops);
            Vec::new()
        });
        stops
    }

    fn top(&mut self) -> f32 {
        self.stops().top
    }

    /// The name of the box to write in that has the focus.
    fn writes_in(&mut self) -> Option<String> {
        let stops = self.stops();
        let (id, _) = &stops.all[stops.focused?];
        id.as_ref().map(ToString::to_string)
    }

    fn press(&mut self, at: Point, button: mouse::Button) {
        self.does(|window, view| window.press(view, at, button));
    }

    fn key(&mut self, key: Named) {
        self.does(|window, view| window.key(view, key));
    }

    fn type_a_letter(&mut self) -> Vec<Message> {
        let key = keyboard::Key::Character("x".into());
        let typed = Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            modifiers: keyboard::Modifiers::empty(),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyX),
            location: keyboard::Location::Standard,
            text: Some("x".into()),
            repeat: false,
        });
        self.does(|window, view| window.send(view, &[typed]))
    }

    fn scroll_to(&mut self, top: f32) {
        self.does(|window, view| {
            let mut look = Look {
                scroll_to: Some(top),
                ..Look::default()
            };
            window.operate(view, &mut look);
            Vec::new()
        });
    }

    /// Give the box `name` the focus, as an application does.
    fn give(&mut self, name: &'static str) {
        self.does(|window, view| {
            let mut focus = operation::focusable::focus::<()>(Id::new(name));
            window.operate(view, &mut focus);
            Vec::new()
        });
    }

    /// Give the second tree's box the focus, and scroll far away from it.
    fn write_and_scroll_away(&mut self) {
        let stops = self.stops();
        let (_, note) = stops.all[2];
        self.press(note.center(), LEFT);
        assert_eq!(self.writes_in().as_deref(), Some("tree-1"));
        self.scroll_to(5000.0);
    }

    /// Open the menu of the tree in the middle of the view, by a press on what is
    /// no control.
    fn open_a_menu(&mut self) {
        let view = self.stops().view;
        let on = |stop: &&(Option<Id>, Rectangle)| stop.1.width > 100.0;
        let stops = self.stops();
        let seen = |stop: &&(Option<Id>, Rectangle)| {
            let y = stop.1.y - stops.top;
            y > view.y + 100.0 && y < view.y + view.height - 100.0
        };
        let (_, note) = stops.all.iter().filter(on).find(seen).expect("a tree");
        let beside = Point::new(note.x + note.width + 30.0, note.center_y() - stops.top);
        self.press(beside, RIGHT);
        assert!(self.window.open_menu().is_some(), "the menu is open");
    }

    /// Close the menu, by a key or by a press beside it.
    fn close_the_menu(&mut self, by_key: bool) {
        if by_key {
            self.key(Named::Escape);
        } else {
            self.press(Point::new(ROOM.width - 2.0, ROOM.height - 2.0), LEFT);
        }
        assert_eq!(self.window.open_menu(), None, "the menu is closed");
    }
}

// A button that is half in view is pressed and opens its menu. The menu is
// closed, the button has the focus, and the list is where it was.
#[test]
fn a_menu_of_a_button_half_in_view_does_not_move_the_list() {
    for has_rows in [false, true] {
        let mut trees = Trees::new(has_rows);
        let (_, button) = trees.stops().all[9];
        let view = trees.stops().view;
        trees.scroll_to(button.y + 20.0 - view.y);
        let stops = trees.stops();
        let top = stops.top;
        let under_the_edge = Point::new(button.center_x(), stops.view.y + 6.0);
        trees.press(under_the_edge, LEFT);
        assert!(trees.window.open_menu().is_some(), "the menu is open");
        assert_eq!(trees.top(), top, "{has_rows}: it is open");
        trees.close_the_menu(true);
        let stops = trees.stops();
        let focused = stops.focused.map(|at| stops.all[at].1);
        assert_eq!(focused, Some(button), "{has_rows}");
        assert_eq!(stops.top, top, "{has_rows}: it is closed");
    }
}

// A reader has scrolled away from the control that has the focus, and opens and
// closes the menu of another tree. They stay where they are, and Tab goes on from
// the control.
#[test]
fn a_menu_does_not_bring_back_a_reader_who_scrolled_away() {
    for (has_rows, by_key) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut trees = Trees::new(has_rows);
        trees.write_and_scroll_away();
        let top = trees.top();
        assert!(top > 4000.0);
        trees.open_a_menu();
        assert_eq!(trees.top(), top, "{has_rows}, {by_key}: it is open");
        trees.close_the_menu(by_key);
        assert_eq!(trees.top(), top, "{has_rows}, {by_key}: it is closed");
        assert_eq!(trees.writes_in().as_deref(), Some("tree-1"));
    }
}

// A box is being written in and is scrolled far away; a menu is opened and
// closed. The box is still built and has the focus, and it is written on: at its
// end, where the toolkit puts the caret of a box that is given the focus.
#[test]
fn what_is_being_written_outlasts_a_menu() {
    for by_key in [true, false] {
        let mut trees = Trees::new(true);
        trees.write_and_scroll_away();
        trees.open_a_menu();
        trees.close_the_menu(by_key);
        let typed = trees.type_a_letter();
        assert_eq!(typed, [Message::Typed("abcx".into())], "{by_key}");
    }
}

// The application answers a menu's row by giving the focus to a box far above in
// the list. The box has it, and the list brings it into view, as it does for
// anything that is given the focus.
#[test]
fn a_box_that_a_menus_row_gives_the_focus_is_brought_into_view() {
    for by_key in [false, true] {
        let mut trees = Trees::new(false);
        trees.scroll_to(5000.0);
        trees.open_a_menu();
        let copy = trees.window.menu_row("Copy").expect("the row is shown");
        let sent = trees.does(|window, view| {
            let sent = if by_key {
                window.key(view, Named::ArrowDown);
                window.send(view, &[key_down(Named::Enter)])
            } else {
                window.point(view, copy.center());
                window.click(view)
            };
            // As the runtime does on the first view after the row was chosen
            let mut focus = operation::focusable::focus::<()>(Id::new("tree-1"));
            window.operate(view, &mut focus);
            sent
        });
        assert_eq!(sent, [Message::Copy]);
        assert_eq!(trees.writes_in().as_deref(), Some("tree-1"), "{by_key}");
        assert!(trees.top() < 200.0, "{by_key}: {}", trees.top());
    }
}

// While a menu is open the application gives the focus to a box outside the list, and
// then the menu closes. The box that was being written in has lost it: its item is no
// longer built for it, and when the focus comes back to it that is a move.
#[test]
fn a_list_knows_that_a_menu_has_closed_when_the_focus_went_elsewhere() {
    for has_rows in [false, true] {
        let mut trees = Trees::new(has_rows);
        trees.write_and_scroll_away();
        trees.open_a_menu();
        trees.give("outside");
        trees.close_the_menu(true);
        assert_eq!(trees.writes_in().as_deref(), Some("outside"));
        if has_rows {
            let left = Id::new("tree-1");
            let stops = trees.stops().all;
            let is_built = stops.iter().any(|(id, _)| id.as_ref() == Some(&left));
            assert!(!is_built, "nothing keeps it");
        } else {
            trees.give("tree-1");
            assert!(trees.top() < 200.0, "it is brought into view");
        }
    }
}
