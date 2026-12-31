// SPDX-License-Identifier: GPL-3.0-only

//! The Settings page in a window, as an application shows it: mounted, given
//! a person's events, and with what it sends taken in.

use super::super::ResetWords;
use super::*;
use crate::popup::{FrozenClock, INFORMATION_DELAY};
use crate::settings::SettingRow;
use crate::spacing::control_height;
use crate::test_renderer::renderer;
use crate::text_style::TextStyle;
use crate::view::part_tests::{block, named};
use crate::view::surface_tests::{bytes, same};
use crate::window::fixture::NoMenus;
use crate::window::{UiEvent, WindowUi};
use cosmic::iced::advanced::renderer::{self, Headless};
use cosmic::iced::advanced::widget::operation::Scrollable;
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::event::Status;
use cosmic::iced::futures::executor;
use cosmic::iced::keyboard::{self, key};
use cosmic::iced::runtime::{
    self,
    user_interface::{Cache, UserInterface},
};
use cosmic::iced::{Color, Event, Point, Rectangle, Size, Vector, mouse, window};
use cosmic::{Element, Renderer, Theme, widget};
use std::time::{Duration, Instant};

#[path = "settings_page_bench.rs"]
mod bench;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Settings(Action),
    /// The switch of the setting of this id, or its Reset.
    Turn(&'static str),
    Close,
}

/// A section: its id, its heading, and each of its settings, with an id, a
/// title and a description.
type Written = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str, &'static str)],
);

/// The page's settings. Their ids say nothing that a search could find, so a
/// setting that is found was found by its words.
const PAGE: [Written; 5] = [
    (
        "s1",
        "Tides",
        &[
            ("a1", "Chart", "Where the water stands at noon."),
            ("a2", "High water", "Ring a bell when it turns."),
            ("a3", "Low water", ""),
            ("a4", "Moon", "Draw it beside the chart."),
        ],
    ),
    (
        "s2",
        "Harbour",
        &[
            ("b1", "Fog bell", "Ring it in a dark fog."),
            ("b2", "Gate", "Close it at dusk."),
            ("b3", "Lamp", ""),
        ],
    ),
    (
        "s3",
        "Woods",
        &[
            ("c1", "Pine", "The dark one on the hill."),
            ("c2", "Elm", "The tall one by the gate."),
            ("c3", "Willow", ""),
            ("c4", "Cedar", ""),
        ],
    ),
    (
        "s4",
        "Paths",
        &[
            ("d1", "Stones", "Count them on the way."),
            ("d2", "Bridges", ""),
            ("d3", "Signs", "Paint them in spring."),
        ],
    ),
    ("s5", "Stores", &[("e1", "Rope", "")]),
];

/// The section the second column begins at.
const SECOND: &str = "s3";

/// An application with a Settings page, for a window to show.
trait Application {
    fn view(&self) -> View<'_, Message>;
    fn update(&mut self, message: Message);
}

/// The application of these tests.
struct App {
    state: State,
    words: PageWords,
    reset: ResetWords,
    /// The settings that are on, which is not their default.
    on: Vec<&'static str>,
    shape: Shape,
}

/// What a test's page has otherwise than the page most of them have.
#[derive(Clone, Copy)]
struct Shape {
    has_a_header: bool,
    /// There is a switch after the search, which sends `Close`.
    after_search: bool,
    /// How many of the sections it has, from the first.
    sections: usize,
    /// The section the second column begins at.
    second: Option<&'static str>,
    /// This section is given no item.
    empty: Option<&'static str>,
    /// In this section every setting after the first belongs to the first,
    /// which is closed.
    closed: Option<&'static str>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            has_a_header: true,
            after_search: false,
            sections: PAGE.len(),
            second: Some(SECOND),
            empty: None,
            closed: None,
        }
    }
}

impl App {
    fn new() -> Self {
        Self {
            state: State::new(),
            words: PageWords {
                search: "Search settings".to_owned(),
                changed_only: "Show changed only".to_owned(),
                no_match_here: "Nothing here matches".to_owned(),
                no_match: "No setting matches".to_owned(),
            },
            reset: ResetWords {
                reset: "Reset to default".to_owned(),
                at_default: "It is at its default".to_owned(),
                changed: "Changed from its default".to_owned(),
            },
            on: Vec::new(),
            shape: Shape::default(),
        }
    }

    /// The application with a page of this shape.
    fn shaped(shape: Shape) -> Self {
        Self {
            shape,
            ..Self::new()
        }
    }
}

impl Application for App {
    /// The page. Its last section has two items that are no rows: the first is
    /// found by "ledger", and the other by the section's heading alone.
    fn view(&self) -> View<'_, Message> {
        let row = |(id, title, description): (&'static str, &'static str, &'static str)| {
            let on = self.on.contains(&id);
            let row = SettingRow::new(title, Switch::new(on, move |_| Message::Turn(id)))
                .description(description)
                .changed(on, Message::Turn(id), &self.reset);
            (id, row)
        };
        let sections = PAGE.map(|(id, heading, rows)| {
            let section = SettingsSection::new(id, heading);
            if self.shape.empty == Some(id) {
                return section;
            }
            let mut rows = rows.iter().copied().map(row);
            let section = if self.shape.closed == Some(id) {
                section.rows(rows.next()).inner(false, rows)
            } else {
                section.rows(rows)
            };
            if id == "s5" {
                section.part("e2", ["Ledger"], block(80.0, 20.0)).part(
                    "e3",
                    [] as [&str; 0],
                    block(80.0, 20.0),
                )
            } else {
                section
            }
        });
        let mut page = SettingsPage::new(&self.state, Message::Settings, &self.words)
            .sections(sections.into_iter().take(self.shape.sections));
        if self.shape.has_a_header {
            page = page.header(PageHeader::new("Settings").back(Message::Close, "Back"));
        }
        if self.shape.after_search {
            page = page.after_search(Switch::new(false, |_| Message::Close).called("Tides"));
        }
        if let Some(second) = self.shape.second {
            page = page.second_column_from(second);
        }
        page.into()
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Settings(action) => drop(self.state.update::<Message>(action)),
            Message::Turn(id) if self.on.contains(&id) => self.on.retain(|on| *on != id),
            Message::Turn(id) => self.on.push(id),
            Message::Close => {}
        }
    }
}

/// A room for each stage, in all of which the settings are higher than what
/// they scroll in.
const ROOMS: [Size; 5] = [
    Size::new(1400.0, 420.0),
    Size::new(1000.0, 420.0),
    Size::new(700.0, 420.0),
    Size::new(360.0, 320.0),
    Size::new(360.0, 180.0),
];

type Event_ = UiEvent<NoMenus, Message>;
type Ui<'a> = UserInterface<'a, Event_, Theme, Renderer>;

/// The application in a window: the page is the whole of it, or a dialog over
/// something else, as large as the window.
struct Window<A = App> {
    app: A,
    room: Size,
    in_a_dialog: bool,
    theme: Theme,
    /// The delay before information shows passes only as a test says
    clock: FrozenClock,
    owner: WindowUi<NoMenus>,
    renderer: Renderer,
    cache: Option<Cache>,
    pointer: mouse::Cursor,
    /// Everything the page sent.
    sent: Vec<Message>,
    /// How long the last view took to make, and then to be laid out.
    took: [Duration; 2],
}

impl<A: Application> Window<A> {
    fn new(app: A, room: Size) -> Self {
        let mut window = Self::unshown(app, room);
        window.frame();
        window
    }

    /// A window that nothing was shown in yet.
    fn unshown(app: A, room: Size) -> Self {
        let owner = WindowUi::new(crate::window::fixture::icon);
        owner.set_focused_for_tests(true);
        Self {
            app,
            room,
            in_a_dialog: false,
            theme: Theme::light(),
            clock: FrozenClock::new(),
            owner,
            renderer: renderer(),
            cache: None,
            pointer: mouse::Cursor::Unavailable,
            sent: Vec::new(),
            took: [Duration::ZERO; 2],
        }
    }

    /// The page built anew over what the last build kept, for `run`; and then
    /// the application is given what was sent.
    fn with_ui<T>(
        &mut self,
        run: impl FnOnce(&mut Ui<'_>, &mut Renderer, mouse::Cursor, &mut Vec<Event_>) -> T,
    ) -> T {
        let mut sent = Vec::new();
        let out = {
            let started = Instant::now();
            let mut view: Element<'_, Message> = self.app.view().into();
            let made = started.elapsed();
            if self.in_a_dialog {
                let dialog = widget::container(view)
                    .width(self.room.width)
                    .height(self.room.height);
                let under = widget::space()
                    .width(cosmic::iced::Length::Fill)
                    .height(cosmic::iced::Length::Fill);
                view = widget::popover(under)
                    .modal(true)
                    .position(widget::popover::Position::Point(Point::ORIGIN))
                    .popup(dialog)
                    .into();
            }
            let root = self.owner.mount(view, Vec::new(), |message| message);
            let cache = self.cache.take().unwrap_or_default();
            let mut ui = UserInterface::build(root, self.room, cache, &mut self.renderer);
            self.took = [made, started.elapsed() - made];
            let out = run(&mut ui, &mut self.renderer, self.pointer, &mut sent);
            self.cache = Some(ui.into_cache());
            out
        };
        for event in sent {
            match event {
                UiEvent::Internal(action) => self.owner.apply(action),
                UiEvent::Application(message) => {
                    self.sent.push(message.clone());
                    self.app.update(message);
                }
            }
        }
        out
    }

    fn send(&mut self, event: Event) {
        self.with_ui(|ui, renderer, pointer, sent| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let _ = ui.update(&[event], pointer, renderer, clipboard, sent);
        });
    }

    /// A few frames: enough for what a frame says of the page to be shown.
    fn frame(&mut self) {
        for _ in 0..3 {
            let drawn = window::Event::RedrawRequested(Instant::now());
            self.send(Event::Window(drawn));
        }
    }

    fn resize(&mut self, room: Size) {
        self.room = room;
        self.frame();
    }

    /// Press the left button in the middle of the part at `path`.
    fn press(&mut self, path: &str) {
        let at = self.seen(path).center();
        self.press_at(at);
    }

    /// Where the entry of the section at this place is, in the list at the
    /// side: a point at its left end. The entries have no names of their own.
    fn entry(&mut self, section: usize) -> Point {
        let entries = self.seen("settings-view/settings/sections");
        let entry = control_height() + Kind::RowList.gap();
        Point::new(
            entries.x + 8.0,
            entries.y + entry * section as f32 + control_height() / 2.0,
        )
    }

    fn press_entry(&mut self, section: usize) {
        let at = self.entry(section);
        self.press_at(at);
    }

    /// Press where the entry of this place is, and say which sections the page
    /// asked its application for.
    fn asked_by_entry(&mut self, section: usize) -> Vec<&str> {
        self.sent.clear();
        self.press_entry(section);
        let asked = self.sent.iter().filter_map(|message| match message {
            Message::Settings(Action(Done::ReadSection(id))) => Some(id.as_str()),
            _ => None,
        });
        asked.collect()
    }

    fn press_at(&mut self, at: Point) {
        self.pointer = mouse::Cursor::Available(at);
        for event in [
            mouse::Event::CursorMoved { position: at },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            self.send(Event::Mouse(event));
        }
        self.frame();
    }

    /// Turn the wheel over the settings, so that they go up by `by`.
    fn wheel(&mut self, by: f32) {
        let cards = "settings-view/settings/cards";
        let cards = if self.boxes().iter().any(|(path, _)| path == cards) {
            self.seen(cards)
        } else {
            Rectangle::with_size(self.room)
        };
        self.pointer = mouse::Cursor::Available(Point::new(
            cards.center_x(),
            cards.center_y().min(self.room.height - 10.0),
        ));
        self.send(Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -by },
        }));
        self.frame();
    }

    fn key(&mut self, key: keyboard::Key, text: Option<&'static str>) {
        self.send(pressed(key, text));
        self.frame();
    }

    /// Press Escape, and say whether something in the window took it.
    fn escape(&mut self) -> Status {
        let key = keyboard::Key::Named(key::Named::Escape);
        let event = pressed(key, None);
        let status = self.with_ui(|ui, renderer, pointer, sent| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            ui.update(&[event], pointer, renderer, clipboard, sent).1[0]
        });
        self.frame();
        status
    }

    /// Type `letters` in what has the focus.
    fn type_in(&mut self, letters: &'static str) {
        for at in 0..letters.len() {
            let letter = &letters[at..=at];
            self.key(keyboard::Key::Character(letter.into()), Some(letter));
        }
    }

    fn stage(&self) -> Option<usize> {
        self.app.view().shown(&self.renderer, self.room).stage()
    }

    /// Turn "Show changed only" on or off.
    fn changed_only(&mut self) {
        let all = self.seen("settings-view/search/changed");
        // The switch is after its words
        self.press_at(Point::new(all.x + all.width - 10.0, all.center_y()));
    }

    /// Every named part's box, before anything is scrolled.
    fn boxes(&self) -> Vec<(String, Rectangle)> {
        self.app.view().shown(&self.renderer, self.room).boxes()
    }

    /// The ids of the items that are shown, in their order.
    fn items(&self) -> Vec<String> {
        let item = |(path, _): (String, Rectangle)| {
            let (_, item) = path.split_once("/card/")?;
            (!item.contains('/')).then(|| item.to_owned())
        };
        self.boxes().into_iter().filter_map(item).collect()
    }

    /// How far down the page's list is scrolled. Its scroller comes after
    /// every other.
    fn scrolled(&mut self) -> f32 {
        #[derive(Default)]
        struct Last(f32);
        impl Operation for Last {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn scrollable(
                &mut self,
                _: Option<&Id>,
                _: Rectangle,
                _: Rectangle,
                at: Vector,
                _: &mut dyn Scrollable,
            ) {
                self.0 = at.y;
            }
        }
        let mut last = Last::default();
        self.with_ui(|ui, renderer, _, _| ui.operate(renderer, &mut last));
        last.0
    }

    /// Where the part at `path` is seen now.
    fn seen(&mut self, path: &str) -> Rectangle {
        let bounds = named(&self.boxes(), path);
        let in_the_list =
            path.contains("/cards/") || self.stage() == Some(4) && path != "settings-view";
        if in_the_list {
            bounds - Vector::new(0.0, self.scrolled())
        } else {
            bounds
        }
    }

    /// Where the item or section `id` is seen now, down from the top of what
    /// the list scrolls in.
    fn down(&mut self, id: &str) -> f32 {
        let ends = format!("/{id}");
        let paths = self.boxes().into_iter().map(|(path, _)| path);
        let path = paths.rev().find(|path| path.ends_with(&ends));
        let path = path.unwrap_or_else(|| panic!("{id} is shown"));
        let scroller = match self.stage() {
            Some(4) => "settings-view",
            _ => "settings-view/settings/cards",
        };
        let top = named(&self.boxes(), scroller).y;
        self.seen(&path).y - top
    }

    /// The window as it is drawn once the pointer has rested at `at` for the
    /// delay before information.
    fn informed_at(&mut self, at: Point) -> Vec<u8> {
        self.pointer = mouse::Cursor::Available(at);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: at }));
        self.clock.pass(INFORMATION_DELAY);
        self.frame();
        self.drawn()
    }

    /// The colour the window has at `at`.
    fn colour(&mut self, at: Point) -> [u8; 4] {
        self.pointer = mouse::Cursor::Unavailable;
        self.frame();
        let first = (at.y as usize * self.room.width as usize + at.x as usize) * 4;
        let drawn = self.drawn();
        std::array::from_fn(|channel| drawn[first + channel])
    }

    /// The window as it is drawn now, four bytes for each pixel. A frame is
    /// delivered first, as the runtime does: what is over the view is drawn only
    /// after it.
    fn drawn(&mut self) -> Vec<u8> {
        let (room, theme) = (self.room, self.theme.clone());
        self.with_ui(|ui, renderer, pointer, sent| {
            let frame = Event::Window(window::Event::RedrawRequested(Instant::now()));
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let _ = ui.update(&[frame], pointer, renderer, clipboard, sent);
            let colour = theme.cosmic().on_bg_color().into();
            let style = renderer::Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            };
            ui.draw(renderer, &theme, &style, pointer);
            let size = Size::new(room.width as u32, room.height as u32);
            renderer.screenshot(size, 1.0, theme.cosmic().bg_color().into())
        })
    }
}

impl Window {
    /// Search for `letters`, in place of what was searched for.
    fn search(&mut self, letters: &'static str) {
        self.app.state.search = Default::default();
        self.press("settings-view/search/box");
        self.type_in(letters);
        assert_eq!(self.app.state.search.value(), letters);
    }

    /// Run the task that puts the focus in the search, as an application's
    /// runtime does.
    fn focus_search(&mut self) {
        let task = self.app.state.focus_search::<Message>();
        let actions = runtime::task::into_stream(task).expect("the task does something");
        for action in executor::block_on_stream(actions) {
            let runtime::Action::Widget(mut operation) = action else {
                panic!("the task does something else: {action:?}");
            };
            self.with_ui(|ui, renderer, _, _| ui.operate(renderer, operation.as_mut()));
        }
        self.frame();
    }

    /// Whether the item `id` is drawn otherwise than it is with no highlight on
    /// the page, in the room at its left.
    fn highlights(&mut self, id: &str) -> bool {
        let ends = format!("/card/{id}");
        let mut paths = self.boxes().into_iter().map(|(path, _)| path);
        let path = paths.find(|path| path.ends_with(&ends));
        let item = self.seen(&path.expect("the item is shown"));
        let at = Point::new(item.x + 8.0, item.y + 20.0);
        let now = self.colour(at);
        let opened_at = self.app.state.opened_at.take();
        let without = self.colour(at);
        self.app.state.opened_at = opened_at;
        now != without
    }

    /// The sections whose entries say that they are being read.
    fn read(&self) -> Vec<&str> {
        let read = self.app.state.list.groups_in_view();
        read.iter().map(Name::as_str).collect()
    }
}

/// The event of `key` being pressed, which types `text`.
fn pressed(key: keyboard::Key, text: Option<&'static str>) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        modifiers: keyboard::Modifiers::default(),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        text: text.map(Into::into),
        repeat: false,
    })
}

/// Every id of the page's items, in their order.
fn every_item() -> Vec<&'static str> {
    let rows = PAGE.iter().flat_map(|(_, _, rows)| rows.iter());
    rows.map(|(id, _, _)| *id).chain(["e2", "e3"]).collect()
}

// Each room shows its stage, whatever is filtered, with none of the mistakes a
// view can hold quietly.
#[test]
fn each_room_has_its_stage_whatever_the_filter_leaves() {
    for (stage, room) in ROOMS.into_iter().enumerate() {
        let mut window = Window::new(App::new(), room);
        let is_sound = |window: &Window, what: &str| {
            assert_eq!(window.stage(), Some(stage), "{room:?}, {what}");
            let problems = window.app.view().problems(&window.renderer, room);
            assert_eq!(problems, [], "{room:?}, {what}");
        };
        is_sound(&window, "no filter");
        for letters in ["gate", "zebra"] {
            window.search(letters);
            is_sound(&window, letters);
        }
        window.app.state = State::new();
        window.changed_only();
        is_sound(&window, "changed only");
    }
}

// A page with less than the others, and with more: without a header, with one
// section alone, and with a part of the application's after the search. In
// every room it has no mistake, its filter works, and its parts are there.
#[test]
fn a_page_may_have_less_and_more() {
    let usual = Shape::default();
    let without_header = Shape {
        has_a_header: false,
        ..usual
    };
    let one_section = Shape {
        sections: 1,
        second: None,
        ..usual
    };
    let with_more = Shape {
        after_search: true,
        ..usual
    };
    for (what, shape) in [
        ("no header", without_header),
        ("one section", one_section),
        ("a part after the search", with_more),
    ] {
        for room in ROOMS {
            let mut window = Window::new(App::shaped(shape), room);
            let is_sound = |window: &Window| {
                let problems = window.app.view().problems(&window.renderer, room);
                assert_eq!(problems, [], "{what} in {room:?}");
            };
            is_sound(&window);
            let there = |window: &Window, part: &str| {
                let path = format!("settings-view/{part}");
                window.boxes().iter().any(|(at, _)| *at == path)
            };
            assert_eq!(there(&window, "title"), shape.has_a_header, "{what}");
            assert_eq!(there(&window, "search/after"), shape.after_search, "{what}");
            if shape.after_search {
                window.press("settings-view/search/after");
                assert_eq!(window.sent.last(), Some(&Message::Close), "{room:?}");
            }
            let count = window.items().len();
            assert_eq!(count, if shape.sections == 1 { 4 } else { 17 }, "{what}");
            window.search("moon");
            assert_eq!(window.items(), ["a4"], "{what} in {room:?}");
            is_sound(&window);
            window.search("zebra");
            assert_eq!(window.items(), [] as [&str; 0], "{what} in {room:?}");
            is_sound(&window);
        }
    }
}

// A second column that is to begin at a section with no items begins at the
// next one that has some, and there is none where no later one has. Neither is
// a mistake: a section may have nothing to show in one view and not in another.
#[test]
fn a_second_column_begins_at_the_next_section_that_has_items() {
    let left_of = |sections, id: &'static str| {
        let shape = Shape {
            sections,
            second: Some(id),
            empty: Some(id),
            ..Shape::default()
        };
        let window = Window::new(App::shaped(shape), ROOMS[0]);
        let problems = window.app.view().problems(&window.renderer, ROOMS[0]);
        assert_eq!(problems, [], "{id} of {sections}");
        let boxes = window.boxes();
        let left = |section: &str| {
            let found = boxes.iter().find(|(path, _)| {
                path.contains("/cards/") && path.ends_with(&format!("/{section}"))
            });
            found.map(|(_, at)| at.x)
        };
        ["s1", "s2", "s3", "s4", "s5"].map(left)
    };
    let [first, s2, s3, s4, s5] = left_of(PAGE.len(), "s3");
    assert_eq!((s2, s3), (first, None));
    assert!(s4 > first, "{s4:?} is right of {first:?}");
    assert_eq!(s5, s4);
    // The last has none, and no later one has
    let [first, s2, s3, s4, s5] = left_of(PAGE.len(), "s5");
    assert_eq!([s2, s3, s4, s5], [first, first, first, None]);
}

// A section that is given no item is not on the page: it has no entry and no
// group, with a filter and without.
#[test]
fn a_section_with_no_items_is_not_on_the_page() {
    let shape = Shape {
        empty: Some("s2"),
        ..Shape::default()
    };
    let mut window = Window::new(App::shaped(shape), ROOMS[1]);
    let boxes = window.boxes();
    assert!(!boxes.iter().any(|(path, _)| path.contains("/s2")));
    // The entries are the other sections', with nothing after the last
    let entries = [Some("s1"), Some("s3"), Some("s4"), Some("s5"), None];
    for (entry, id) in entries.into_iter().enumerate() {
        assert_eq!(window.asked_by_entry(entry), Vec::from_iter(id), "{entry}");
    }
    // Its heading finds nothing
    window.search("harbour");
    assert_eq!(window.items(), [] as [&str; 0]);
}

// A second column that begins at the first section, or at none, is no second
// column, and is reported.
#[test]
fn a_second_column_at_no_later_section_is_a_mistake() {
    for second in ["s1", "zebra"] {
        let app = App::shaped(Shape {
            second: Some(second),
            ..Shape::default()
        });
        let window = Window::new(app, ROOMS[0]);
        let problems = window.app.view().problems(&window.renderer, ROOMS[0]);
        let is_it = |problem: &crate::view::Problem| {
            matches!(problem.mistake, crate::view::Mistake::SecondColumnAtNoGroup)
        };
        assert!(problems.iter().any(is_it), "{second}: {problems:?}");
    }
}

// A row is found by its title, its description and its section's heading, and
// by two words that are in two of them. An item that is no row is found by the
// words it was given and the heading. In every stage.
#[test]
fn a_search_finds_a_row_by_title_description_and_heading() {
    for room in ROOMS {
        let mut window = Window::new(App::new(), room);
        assert_eq!(window.items(), every_item(), "{room:?}");
        for (letters, found) in [
            ("cedar", &["c4"][..]),
            ("PAINT", &["d3"]),
            ("harbour", &["b1", "b2", "b3"]),
            // A title and a description, in two sections
            ("gate", &["b2", "c2"]),
            // A heading and a description, a title and a description
            ("dark woods", &["c1"]),
            ("fog dark", &["b1"]),
            ("dark tides", &[]),
            ("ledger", &["e2"]),
            ("stores", &["e1", "e2", "e3"]),
        ] {
            window.search(letters);
            assert_eq!(window.items(), found, "{letters} in {room:?}");
        }
    }
}

// Only what is not at its default: a part that is no row is no setting. It is
// one filter with the search. A setting that is put back is shown until the
// filter is let go, and one that is changed since is shown too.
#[test]
fn only_changed_settings_are_shown_when_that_is_asked() {
    for room in ROOMS {
        let mut app = App::new();
        app.on = vec!["a2", "b1", "c1"];
        let mut window = Window::new(app, room);
        window.changed_only();
        assert_eq!(window.items(), ["a2", "b1", "c1"], "{room:?}");
        window.search("dark");
        assert_eq!(window.items(), ["b1", "c1"], "{room:?}");
        window.app.update(Message::Turn("b1"));
        assert_eq!(window.items(), ["b1", "c1"], "{room:?}");
        window.app.state.search = Default::default();
        window.app.update(Message::Turn("d2"));
        window.frame();
        assert_eq!(window.items(), ["a2", "b1", "c1", "d2"], "{room:?}");
        window.changed_only();
        assert_eq!(window.items(), every_item(), "{room:?}");
        window.changed_only();
        assert_eq!(window.items(), ["a2", "c1", "d2"], "{room:?}");
    }
}

// The press that puts a setting back moves nothing: its dot goes and its row
// stays, so a second press is on the same switch and undoes the first.
#[test]
fn a_setting_put_back_is_still_under_the_pointer() {
    let mut app = App::new();
    app.on = vec!["a2", "b1", "c1"];
    let mut window = Window::new(app, ROOMS[1]);
    window.changed_only();
    let row = "settings-view/settings/cards/columns/column-1/s2/card/b1";
    let before = window.boxes();
    let dot = window.seen(&format!("{row}/label/changed")).center();
    let changed = window.colour(dot);
    let switch = window.seen(&format!("{row}/control")).center();
    window.press_at(switch);
    assert_eq!(window.app.on, ["a2", "c1"]);
    assert_eq!(window.boxes(), before);
    assert_ne!(window.colour(dot), changed, "the dot goes");
    window.press_at(switch);
    assert_eq!(window.app.on, ["a2", "c1", "b1"]);
    assert_eq!(window.colour(dot), changed);
}

// Where nothing matches a line says so, under columns that are where they were
// and as wide.
#[test]
fn nothing_matching_is_said_and_moves_nothing() {
    for room in ROOMS {
        let mut window = Window::new(App::new(), room);
        let kept = |window: &Window| -> Vec<(String, Rectangle)> {
            let mut kept = window.boxes();
            kept.retain(|(path, _)| {
                !path.contains("/cards/") && !path.starts_with("settings-view/settings")
            });
            kept
        };
        let columns = |window: &Window| -> Vec<(f32, f32)> {
            let boxes = window.boxes();
            let column = |(path, bounds): &(String, Rectangle)| {
                let name = path.rsplit('/').next()?;
                name.starts_with("column-")
                    .then_some((bounds.x, bounds.width))
            };
            boxes.iter().filter_map(column).collect()
        };
        let says_so = |window: &Window| {
            let boxes = window.boxes();
            boxes.iter().any(|(path, _)| path.ends_with("/nothing"))
        };
        let (before, wide) = (kept(&window), columns(&window));
        assert!(!wide.is_empty());
        assert!(!says_so(&window));
        window.search("zebra");
        assert_eq!(window.items(), [] as [&str; 0]);
        assert!(says_so(&window), "{room:?}");
        assert_eq!(kept(&window), before, "{room:?}");
        assert_eq!(columns(&window), wide, "{room:?}");
        // Something matches again
        window.search("gate");
        assert!(!says_so(&window), "{room:?}");
        assert_eq!(columns(&window), wide, "{room:?}");
    }
}

// A letter goes where the caret is, in every stage, while the settings round
// the box come and go because of the letters.
#[test]
fn the_search_box_keeps_its_caret_and_its_text_in_every_stage() {
    let mut window = Window::new(App::new(), ROOMS[0]);
    window.press("settings-view/search/box");
    window.type_in("gte");
    window.key(keyboard::Key::Named(key::Named::ArrowLeft), None);
    window.key(keyboard::Key::Named(key::Named::ArrowLeft), None);
    window.type_in("a");
    assert_eq!(window.app.state.search.value(), "gate");
    assert_eq!(window.items(), ["b2", "c2"]);
    let mut typed = "gate".to_owned();
    for (at, room) in [(1, "x"), (2, "y"), (3, "z"), (4, "v"), (0, "w")] {
        window.resize(ROOMS[at]);
        assert_eq!(window.stage(), Some(at));
        window.type_in(room);
        let caret = typed.len() - 2;
        typed.insert_str(caret, room);
        assert_eq!(window.app.state.search.value(), typed, "stage {at}");
    }
}

// The reader who goes elsewhere on purpose has done with what a link showed:
// by an entry, as by the application's word. Scrolling is no such thing. An
// entry keeps the filter, and takes the reader to what it leaves of its section.
#[test]
fn an_entry_pressed_lets_go_of_the_highlight_and_keeps_the_filter() {
    let mut app = App::new();
    app.on = every_item();
    app.state.open_at("b2");
    let mut window = Window::new(app, ROOMS[1]);
    window.wheel(40.0);
    window.wheel(-40.0);
    assert!(window.highlights("b2"), "scrolling keeps it");
    window.press_entry(2);
    assert!(window.down("s3").abs() < 1.0);
    window.app.state.list.reveal_group("s2");
    window.frame();
    assert!(!window.highlights("b2"));
    assert_eq!(window.app.state.opened_at, None);

    window.search("the");
    let found = window.items();
    assert!(found.len() < every_item().len());
    assert_eq!(window.scrolled(), 0.0);
    window.press_entry(2);
    assert!(window.scrolled() > 0.0);
    assert!(window.down("s3").abs() < 1.0);
    assert_eq!(window.items(), found, "the filter is as it was");
}

// The application's Ctrl+F: what is typed next goes in the search box, in
// place of what was there, whatever had the focus and in every stage.
#[test]
fn the_focus_is_put_in_the_search() {
    for room in ROOMS {
        let mut window = Window::new(App::new(), room);
        window.focus_search();
        window.type_in("gate");
        assert_eq!(window.app.state.search.value(), "gate", "{room:?}");
        window.focus_search();
        window.type_in("elm");
        assert_eq!(window.app.state.search.value(), "elm", "{room:?}");
        // The focus is let go, the reader goes on, and it is asked for again
        window.app.state.open_at("d2");
        window.frame();
        window.escape();
        window.type_in("x");
        assert_eq!(window.app.state.search.value(), "", "{room:?}");
        window.focus_search();
        window.type_in("p");
        assert_eq!(window.app.state.search.value(), "p", "{room:?}");
        assert_eq!(window.scrolled(), 0.0, "{room:?}");
    }
}

// Escape in the box empties it where something is typed, as its clear button
// does, and is taken: the caret stays. In an empty box it goes on to the
// application.
#[test]
fn escape_empties_the_search_and_in_an_empty_one_is_the_applications() {
    let mut window = Window::new(App::new(), ROOMS[1]);
    window.search("gate");
    assert_eq!(window.escape(), Status::Captured);
    assert_eq!(window.app.state.search.value(), "");
    assert_eq!(window.items(), every_item());
    window.type_in("elm");
    assert_eq!(window.app.state.search.value(), "elm");
    assert_eq!(window.escape(), Status::Captured);
    assert_eq!(window.escape(), Status::Ignored);
    let undo = crate::short_text_box::Action::Undo;
    drop(
        window
            .app
            .state
            .update::<Message>(Action(Done::Search(undo))),
    );
    assert_eq!(window.app.state.search.value(), "elm");
}

// The entry that was pressed is the one being read, though the list may end too
// soon for its section to come to the top, until the reader moves away.
#[test]
fn an_entry_pressed_is_current_until_the_reader_moves_away() {
    let mut window = Window::new(App::new(), ROOMS[1]);
    assert_eq!(window.read(), ["s1"]);
    window.press_entry(2);
    assert_eq!(window.read(), ["s3"]);
    assert!(window.down("s3").abs() < 1.0);
    // The last section: its card ends the list.
    window.press_entry(4);
    assert_eq!(window.read(), ["s5"]);
    let entries = [0, 1, 2, 3, 4].map(|section| window.entry(section));
    let drawn = entries.map(|at| window.colour(at));
    let current = drawn.map(|colour| colour != drawn[0]);
    assert_eq!(current, [false, false, false, false, true], "{drawn:?}");
    assert!(window.down("s5") > 40.0, "it cannot come to the top");
    window.frame();
    assert_eq!(window.read(), ["s5"]);
    window.wheel(-60.0);
    assert_ne!(window.read(), ["s5"], "the reader moved away");
    window.wheel(-4000.0);
    assert_eq!(window.read(), ["s1"]);
}

// Every section has its entry whatever the filter leaves, so the row of them
// wraps as it did. One with nothing to show cannot be pressed, and one that has
// something can.
#[test]
fn an_entry_whose_section_shows_nothing_cannot_be_pressed() {
    // Narrow enough for the entries to be two lines
    let mut window = Window::new(App::new(), Size::new(300.0, 420.0));
    assert_eq!(window.stage(), Some(2));
    let entries = window.seen("settings-view/settings/sections");
    assert!(entries.height > control_height());
    for letters in ["gate", "zebra"] {
        window.search(letters);
        let now = window.seen("settings-view/settings/sections");
        assert_eq!(now, entries, "{letters}");
    }
    let mut window = Window::new(App::new(), ROOMS[1]);
    window.search("harbour");
    for (section, id) in [(0, None), (1, Some("s2")), (4, None)] {
        let asked = window.asked_by_entry(section);
        assert_eq!(asked, Vec::from_iter(id), "the entry of {section}");
    }
}

// The entry says why it cannot be pressed, in the page's words.
#[test]
fn an_entry_whose_section_shows_nothing_says_why() {
    // Two pages that differ in those words alone are drawn otherwise where the
    // words are shown, and nowhere else.
    let mut pages = ["No pine in this wood", "Nor an elm"].map(|words| {
        let mut window = Window::new(App::new(), ROOMS[1]);
        window.app.words.no_match_here = words.to_owned();
        // Said to the state: a caret in the box would blink in one page and
        // not in the other
        let typed = Action(Done::Search(edited("harbour")));
        drop(window.app.state.update::<Message>(typed));
        window.frame();
        window
    });
    for (section, says) in [(0, true), (1, false), (3, true)] {
        let [one, other] = pages.each_mut().map(|window| {
            let at = window.entry(section);
            window.informed_at(at)
        });
        assert_eq!(one != other, says, "the entry of {section}");
    }
}

// The words that were typed are marked on the page itself, in a heading and in a
// row's title, in both themes: behind the first letters, down to the foot of
// their line, is the accent over what is beside the words.
#[test]
fn a_search_is_marked_on_the_page() {
    for theme in [Theme::light(), Theme::dark()] {
        let mut window = Window::new(App::new(), ROOMS[1]);
        window.theme = theme;
        let section = "settings-view/settings/cards/columns/column-1/s1";
        let places = |window: &mut Window| {
            let heading = window.seen(section);
            let title = window.seen(&format!("{section}/card/a1/label"));
            [
                (heading, TextStyle::SectionHeading, "Tides"),
                (title, TextStyle::Interface, "Chart"),
            ]
            .map(|(text, style, words)| {
                let foot = text.y + style.line() - 1.0;
                let after = text.x + style.width_of(words) + 3.0;
                [text.x + 1.0, after].map(|x| Point::new(x, foot))
            })
        };
        for [word, beside] in places(&mut window) {
            assert_eq!(window.colour(word), window.colour(beside), "no search");
        }
        window.search("tides chart");
        assert_eq!(window.items(), ["a1", "a4"]);
        for [word, beside] in places(&mut window) {
            let mut accent: Color = window.theme.cosmic().accent_color().into();
            accent.a = 0.32;
            let [red, green, blue, _] = window.colour(beside);
            let mark = crate::kept::flat(accent.into(), Color::from_rgb8(red, green, blue));
            let drawn = window.colour(word);
            assert!(same(drawn, bytes(mark)), "{drawn:?} and not {mark:?}");
        }
    }
}

// The words that find a setting are the ones marked in it and in its heading.
#[test]
fn what_is_marked_is_what_was_searched_for() {
    let mut state = State::new();
    drop(state.update::<Message>(Action(Done::Search(edited("dark tides")))));
    let row = SettingRow::new("Chart in the dark", Switch::new(false, |_| Message::Close));
    let section = SettingsSection::new("s1", "Tides").rows([("a1", row)]);
    let section = section.filtered(&state.filter());
    let words = crate::view::SearchWords::typed("dark tides");
    assert_eq!(section.words, words);
    let marked = section.items.iter().map(|item| match &item.holds {
        crate::settings::Holds::Row(row) => row.words.clone(),
        crate::settings::Holds::Other { .. } => Default::default(),
    });
    assert_eq!(marked.collect::<Vec<_>>(), [words]);
}

// A link goes to a setting before the page was ever shown: it is at the top,
// highlighted, and no filter hides it. In every stage.
#[test]
fn a_link_opened_before_the_page_was_shown_goes_to_its_setting() {
    for room in ROOMS {
        let mut app = App::new();
        app.state.changed_only = Some(Default::default());
        app.state.open_at("b2");
        let mut window = Window::new(app, room);
        assert_eq!(window.items(), every_item(), "{room:?}");
        assert!(window.down("b2").abs() < 1.0, "{room:?}");
        assert!(window.highlights("b2"), "{room:?}");
        // And one to a section, which highlights nothing.
        window.app.state.open_section("s1");
        window.frame();
        window.app.state.open_section("s2");
        window.frame();
        assert!(window.down("s2").abs() < 1.0, "{room:?}");
        assert_eq!(window.app.state.opened_at, None, "{room:?}");
    }
}

// A link to a setting of a setting that the application leaves closed goes
// nowhere: what is closed is closed. Where the application opens it, the page has
// it, highlighted, at the top; and when the reader closes it again it goes with
// the others, though it was linked to. In every stage.
#[test]
fn a_link_to_a_setting_of_a_closed_one_shows_it_while_that_is_open() {
    let without = |hidden: &[&str]| -> Vec<&str> {
        let mut items = every_item();
        items.retain(|id| !hidden.contains(id));
        items
    };
    for room in ROOMS {
        let mut window = Window::new(
            App::shaped(Shape {
                closed: Some("s2"),
                ..Shape::default()
            }),
            room,
        );
        assert_eq!(window.items(), without(&["b2", "b3"]), "{room:?}");
        window.app.state.open_at("b2");
        window.frame();
        assert_eq!(window.items(), without(&["b2", "b3"]), "{room:?}");
        window.app.shape.closed = None;
        window.app.state.open_at("b2");
        window.frame();
        assert_eq!(window.items(), without(&[]), "{room:?}");
        assert!(window.down("b2").abs() < 1.0, "{room:?}");
        assert!(window.highlights("b2"), "{room:?}");
        window.app.shape.closed = Some("s2");
        window.frame();
        assert_eq!(window.items(), without(&["b2", "b3"]), "{room:?}");
    }
}

// A link lets go of a search as the clear button does: the words are gone, and
// Undo in the box brings them back.
#[test]
fn a_link_lets_go_of_a_search_and_undo_brings_it_back() {
    for room in ROOMS {
        for to_a_section in [false, true] {
            let mut window = Window::new(App::new(), room);
            window.search("zebra");
            assert_eq!(window.items(), [] as [&str; 0]);
            if to_a_section {
                window.app.state.open_section("s2");
            } else {
                window.app.state.open_at("b2");
            }
            window.frame();
            assert_eq!(window.app.state.search.value(), "");
            assert_eq!(window.items(), every_item(), "{room:?}");
            let at = if to_a_section { "s2" } else { "b2" };
            assert!(window.down(at).abs() < 1.0, "{room:?}");
            let undo = crate::short_text_box::Action::Undo;
            drop(
                window
                    .app
                    .state
                    .update::<Message>(Action(Done::Search(undo))),
            );
            assert_eq!(window.app.state.search.value(), "zebra");
        }
    }
}

// A link to what is not on the page: the filter goes, as for any link, and
// nothing moves and nothing is highlighted. The next link is as any.
#[test]
fn a_link_to_a_setting_that_is_not_there_moves_nothing() {
    for room in ROOMS {
        let mut window = Window::new(App::new(), room);
        window.wheel(60.0);
        let before = window.scrolled();
        assert!(before > 0.0, "{room:?}");
        let drawn = window.drawn();
        window.app.state.open_at("zebra");
        window.frame();
        assert_eq!(window.scrolled(), before, "{room:?}");
        assert!(window.drawn() == drawn, "{room:?}: something is drawn anew");
        window.app.state.open_at("b2");
        window.frame();
        assert!(window.down("b2").abs() < 1.0, "{room:?}");
        assert!(window.highlights("b2"), "{room:?}");
    }
}

// Where the page scrolls whole its switch scrolls with it, and stays under the
// pointer that turns it: the page is not moved while the cards begin in sight or
// below it. From further down it goes back to where they begin, and no further.
#[test]
fn show_changed_only_moves_the_page_no_more_than_it_must() {
    let mut app = App::new();
    app.on = every_item();
    let mut window = Window::new(app, ROOMS[4]);
    let switch = "settings-view/search/changed";
    let cards = "settings-view/settings/cards";
    let above = window.seen(switch).y - 4.0;
    assert!(above > 0.0);
    window.wheel(above);
    assert_eq!(window.scrolled(), above);
    for is_on in [true, false] {
        let before = window.seen(switch);
        window.changed_only();
        assert_eq!(window.app.state.changed_only.is_some(), is_on);
        assert_eq!(window.seen(switch), before);
    }
    window.wheel(1000.0);
    assert!(window.seen(cards).y < 0.0);
    let turned = Action(Done::ChangedOnly(Some(Default::default())));
    drop(window.app.state.update::<Message>(turned));
    window.frame();
    assert_eq!(window.seen(cards).y, 0.0);
}

// Results are read from the first, and nothing in them is highlighted; to let
// the filter go leaves the reader where they are.
#[test]
fn a_filter_goes_to_the_first_result_and_lets_go_of_the_highlight() {
    for room in ROOMS {
        for by_search in [true, false] {
            let mut app = App::new();
            app.on = every_item();
            app.state.open_at("b2");
            let mut window = Window::new(app, room);
            assert!(window.scrolled() > 0.0);
            if by_search {
                // Said to the state, as the box is out of sight in the last
                // stage. Spaces are no words, and change nothing.
                drop(
                    window
                        .app
                        .state
                        .update::<Message>(Action(Done::Search(edited("  ")))),
                );
                assert!(window.app.state.opened_at.is_some());
                drop(
                    window
                        .app
                        .state
                        .update::<Message>(Action(Done::Search(edited("r")))),
                );
            } else {
                let all = Action(Done::ChangedOnly(Some(Default::default())));
                drop(window.app.state.update::<Message>(all));
            }
            window.frame();
            let is_whole = window.stage() == Some(4);
            let top = if is_whole && !by_search {
                named(&window.boxes(), "settings-view/settings/cards").y
            } else {
                0.0
            };
            assert_eq!(window.scrolled(), top, "{room:?}");
            assert_eq!(window.app.state.opened_at, None);
            // The reader goes on to a row, and lets the filter go.
            window.wheel(150.0);
            let first = |window: &mut Window| {
                let items = window.items();
                let mut downs = items.into_iter().map(|id| (window.down(&id), id));
                downs.find(|(down, _)| *down >= 0.0).expect("a row is seen")
            };
            let before = first(&mut window);
            if by_search {
                drop(
                    window
                        .app
                        .state
                        .update::<Message>(Action(Done::Search(edited("")))),
                );
            } else {
                drop(
                    window
                        .app
                        .state
                        .update::<Message>(Action(Done::ChangedOnly(None))),
                );
            }
            window.frame();
            let after = window.down(&before.1);
            assert!(
                (after - before.0).abs() < 1.0,
                "{room:?}: {before:?} {after}"
            );
        }
    }
}

/// The search box is told that it holds `value` now.
fn edited(value: &str) -> crate::short_text_box::Action {
    use crate::short_text_box::{By, Edit, Since};
    crate::short_text_box::Action::Edit(Edit {
        replaced: Edit::ALL,
        with: value.to_owned().into(),
        by: By::Other,
        since: Since::default(),
        hidden: false,
    })
}

// In a dialog the page is what it is in a window.
#[test]
fn the_page_in_a_dialog_is_the_page() {
    let mut app = App::new();
    app.state.open_at("c2");
    let mut window = Window::new(app, ROOMS[1]);
    window.in_a_dialog = true;
    window.frame();
    assert!(window.down("c2").abs() < 1.0);
    window.search("gate");
    assert_eq!(window.items(), ["b2", "c2"]);
    assert_eq!(window.scrolled(), 0.0);
    window.app.state = State::new();
    window.frame();
    window.press_entry(4);
    assert_eq!(window.read(), ["s5"]);
    window.changed_only();
    assert_eq!(window.items(), [] as [&str; 0]);
}
