// SPDX-License-Identifier: GPL-3.0-only
//! Menus that sources declare, under a window root, through the native
//! runtime: a row's right-click menu and a button's menu are the window's
//! one chain, opened at the pointer (or, from the keyboard, at the focused
//! control), built from what their source declares now, and acting on the
//! target they were opened on.

use super::*;
use crate::layout::Side;
use crate::menu::{Menu, MenuItem};
use crate::popup::{FocusProbe, Panel};
use crate::test_renderer::renderer;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::widget as native;
use cosmic::iced::{Point, keyboard, window as native_window};
use std::time::Instant;

/// The roots of the app's own
#[derive(Clone, Debug, PartialEq)]
enum Root {
    /// A click menu of another area
    Other,
    /// Row A's right-click menu, where the app provides it
    RowA(Invocation),
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Chose(String),
}

type Ev = UiEvent<Root, Message>;

/// The menu of the row `name`, which is the row at `place`: its actions name
/// the row, or where the app knows its rows by their place, the place
fn row_menu(rows: &Rows, name: &'static str, place: usize) -> Menu<Message> {
    let target = if rows.by_place {
        place.to_string()
    } else {
        name.to_string()
    };
    let copy = match (name, &rows.label) {
        ("A", Some(label)) => label.clone(),
        _ => "Copy".into(),
    };
    [copy, "Rename".to_string()]
        .into_iter()
        .fold(Menu::new(), |menu, label| {
            let chosen = Message::Chose(format!("{label} {target}"));
            menu.item(MenuItem::new(label, chosen))
        })
}

/// The window's state as the app has it
#[derive(Clone, Default)]
struct Rows {
    /// The two rows in the other order
    swapped: bool,
    /// Row A has left
    without_a: bool,
    /// What the rows' messages name is the row's place now, not the row
    by_place: bool,
    /// What row A's Copy says now
    label: Option<String>,
    /// Row A's menu is provided by the app, not declared by the row
    provided: bool,
    /// What stands at the start of each row
    inner: Inner,
    /// Row B declares its menu under row A's identity
    twins: bool,
    /// What the rows are held in
    held: Held,
}

/// What the rows are held in, each of which has a widget in it laid out,
/// traversed or kept in a way of its own
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Held {
    /// The window's own column
    #[default]
    Column,
    /// A list of two forms, the first of which does not fit a window 600
    /// wide: both declare the rows, and one is shown
    Forms,
    /// A part that is kept as it was while the rows are the same. The
    /// rows' buttons then have no names: the toolkit's `lazy` does not keep
    /// the state of a named widget.
    Kept,
    /// A pop-up of the toolkit's, which traverses what it shows again at
    /// each step of an event
    PopUp,
}

/// A source at the start of a row, inside the row's own menu
#[derive(Clone, Copy, Default, PartialEq)]
enum Inner {
    #[default]
    None,
    /// Its right-click menu is empty
    Empty,
    /// Its right-click menu's messages are of a type the window does not
    /// take
    Foreign,
    /// The same of a button's menu
    ForeignButton,
}

/// The message of a component whose view is mapped into the app's
#[derive(Clone, Debug, PartialEq)]
struct Inside;

fn panels<'a>(window: &'a WindowUi<Root>, rows: &Rows) -> Vec<Panel<'a, Ev>> {
    let Some(request) = window.chain() else {
        return Vec::new();
    };
    match request.root() {
        Root::Other => request.menu_panels(
            Menu::new().item(MenuItem::new(
                "Elsewhere",
                UiEvent::Application(Message::Chose("Elsewhere".into())),
            )),
            "other",
            Id::new("other"),
            MenuPlace::Beside {
                side: Side::Below,
                width: None,
            },
        ),
        Root::RowA(invocation) => request.menu_panels(
            row_menu(rows, "A", 0).map(UiEvent::Application),
            "provided",
            Id::new("row-A"),
            MenuPlace::Invocation(*invocation),
        ),
    }
}

fn inner<'a>(inner: Inner, name: &str) -> Element<'a, Message> {
    let source = Id::new(format!("inner-{name}"));
    let space = || native::space().width(40).height(20);
    let menu = || Menu::new().item(MenuItem::new("Inside", Inside));
    match inner {
        Inner::None => space().into(),
        Inner::Empty => crate::window::context_menu(source, Menu::new(), space()),
        Inner::Foreign => crate::window::context_menu(source, menu(), space())
            .map(|Inside| Message::Chose("inside".into())),
        Inner::ForeignButton => {
            let button = native::button(space()).padding(0).on_press(Toggle);
            crate::window::menu_button(source, menu(), button)
                .map(|Inside| Message::Chose("inside".into()))
        }
    }
}

fn row<'a>(rows: &Rows, name: &'static str, place: usize) -> Element<'a, Message> {
    let button = native::button(native::space().width(30).height(20)).padding(0);
    let button = match rows.held {
        Held::Kept => button.into(),
        _ => crate::popup::focus_target(format!("button-{name}"), button).into(),
    };
    let content = native::row(vec![
        inner(rows.inner, name),
        crate::text_style::TextStyle::Interface
            .text(name)
            .width(Length::Fill)
            .into(),
        Element::new(Claimer {
            content: native::space().width(40).height(20).into(),
        }),
        button,
    ])
    .width(300)
    .height(40);
    let source = Id::new(format!("row-{}", if rows.twins { "A" } else { name }));
    if rows.provided && name == "A" {
        return crate::window::context_root(
            source,
            |invocation| Some(Root::RowA(invocation)),
            content,
        );
    }
    crate::window::context_menu(source, row_menu(rows, name, place), content)
}

fn view<'w>(window: &'w WindowUi<Root>, rows: &Rows) -> Element<'w, Ev> {
    let other = crate::window::trigger(
        "other",
        Root::Other,
        crate::popup::focus_target(
            "other",
            native::button(native::space().width(60).height(30))
                .padding(0)
                .on_press(Toggle),
        )
        .on_activate(Toggle),
    );
    let mut names = if rows.swapped {
        vec!["B", "A"]
    } else {
        vec!["A", "B"]
    };
    names.retain(|name| *name != "A" || !rows.without_a);
    // An area whose menu the app provides, of whatever its state says
    let picked = crate::window::context_root(
        "picked",
        |invocation: Invocation| (invocation.entry == Entry::Pointer).then_some(Root::Other),
        native::space().width(300).height(40),
    );
    let state = rows.clone();
    let shown = move || {
        let rows = names.iter().enumerate();
        native::column(rows.map(|(place, name)| row(&state, name, place))).into()
    };
    let parts = vec![
        other,
        held(rows, shown),
        picked,
        native::space().height(260).into(),
    ];
    window
        .mount(native::column(parts), panels(window, rows), |message| {
            message
        })
        .into()
}

/// The rows that `shown` makes, held as `rows` says
fn held(
    rows: &Rows,
    shown: impl Fn() -> Element<'static, Message> + Clone + 'static,
) -> Element<'static, Message> {
    use crate::layout::{Level, Stage, child, stages};
    match rows.held {
        Held::Column => shown(),
        Held::Forms => {
            let wide = shown.clone();
            let wide = child(move |_| {
                let beside = native::space().width(500);
                native::row(vec![wide(), beside.into()]).into()
            });
            stages(vec![
                Stage::new(Level::Preferred, wide),
                Stage::new(Level::Strong, child(move |_| shown())),
            ])
            .into()
        }
        Held::Kept => native::lazy((rows.swapped, rows.twins), move |_| shown()).into(),
        Held::PopUp => cosmic::widget::popover(native::space().width(300).height(80))
            .popup(shown())
            .into(),
    }
}

/// A marker that takes a right press for its surface's menu, telling the
/// app what was right-clicked (as a conversation's items do)
struct Claimer<'a> {
    content: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for Claimer<'_> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay);
    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
        ) && cursor.is_over(layout.bounds())
        {
            shell.publish(Message::Chose("marked".into()));
            shell.capture_event();
            crate::window::claim_right_press();
        }
    }
}

struct App {
    window: WindowUi<Root>,
    rows: Rows,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    app: Vec<Message>,
    actions: Vec<WindowAction<Root>>,
    /// The window's size
    size: Size,
}

const SIZE: Size = Size::new(600.0, 500.0);

impl App {
    fn new(rows: Rows) -> Self {
        let renderer = renderer();
        let mut app = Self {
            window: WindowUi::new(crate::window::fixture::icon),
            rows,
            renderer,
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            app: Vec::new(),
            actions: Vec::new(),
            size: SIZE,
        };
        app.frame();
        app
    }

    fn send(&mut self, events: &[Event]) {
        let mut published = Vec::new();
        {
            let root = view(&self.window, &self.rows);
            let cache = self.cache.take().unwrap_or_default();
            let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
            for event in events {
                let _ = ui.update(
                    std::slice::from_ref(event),
                    self.cursor,
                    &mut self.renderer,
                    &mut cosmic::iced::advanced::clipboard::Null,
                    &mut published,
                );
            }
            self.cache = Some(ui.into_cache());
        }
        for event in published {
            match event {
                UiEvent::Internal(action) => {
                    self.actions.push(action.clone());
                    self.window.apply(action);
                }
                UiEvent::Application(message) => self.app.push(message),
            }
        }
    }

    fn frame(&mut self) {
        for _ in 0..2 {
            self.send(&[Event::Window(native_window::Event::RedrawRequested(
                Instant::now(),
            ))]);
        }
    }

    fn visible(&self, id: &Id) -> Option<Rectangle> {
        self.window.anchors().visible(id)
    }

    fn point(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(&[Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        self.frame();
    }

    fn press(&mut self, at: Point, button: mouse::Button) {
        self.point(at);
        self.send(&[Event::Mouse(mouse::Event::ButtonPressed(button))]);
        self.send(&[Event::Mouse(mouse::Event::ButtonReleased(button))]);
        self.frame();
    }

    fn key(&mut self, key: keyboard::key::Named, modifiers: keyboard::Modifiers) {
        self.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: keyboard::Key::Named(key),
            key: keyboard::Key::Named(key),
            modifiers,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
        })]);
        self.frame();
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let root = view(&self.window, &self.rows);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
        ui.operate(&self.renderer, operation);
        self.cache = Some(ui.into_cache());
    }

    fn focus(&mut self, id: Id) {
        self.operate(&mut operation::focusable::focus::<()>(id));
        self.frame();
    }

    fn focused_bounds(&mut self) -> Option<Rectangle> {
        let mut probe = FocusProbe::default();
        self.operate(&mut probe);
        probe.focused_bounds()
    }

    fn declared(&self) -> Option<Declared> {
        self.window.declared().cloned()
    }

    /// The sources that share an identity, as the window reports them, and
    /// nothing else is reported
    fn shared(&self) -> Vec<Id> {
        let mistakes = self.window.menu_mistakes().into_iter();
        mistakes
            .map(|mistake| match mistake {
                MenuMistake::SharedIdentity { source } => source,
                foreign => panic!("{foreign:?}"),
            })
            .collect()
    }

    fn is_closed(&self) -> bool {
        self.window.chain().is_none() && self.window.declared().is_none()
    }

    fn surfaces(&self) -> Vec<Rectangle> {
        self.window.anchors().surfaces()
    }

    /// The open menu's row labelled `label`
    fn menu_row(&self, label: &str) -> Rectangle {
        let namespace = match self.window.declared() {
            Some(declared) => format!("declared-{:?}", declared.source()),
            None => "provided".to_string(),
        };
        self.visible(&crate::menu_surface::row_id(
            &namespace,
            &[],
            crate::menu_surface::row_key(label, false, 0),
        ))
        .unwrap_or_else(|| panic!("the menu's {label} is shown"))
    }
}

fn row_bounds(app: &App, name: &str) -> Rectangle {
    app.visible(&Id::new(format!("row-{name}")))
        .unwrap_or_else(|| panic!("row {name} is shown"))
}

#[test]
fn a_right_press_opens_the_rows_menu_at_the_pointer_in_place_of_an_open_menu() {
    let mut app = App::new(Rows::default());
    app.press(
        app.visible(&Id::new("other")).unwrap().center(),
        mouse::Button::Left,
    );
    assert_eq!(
        app.window.chain().map(|chain| chain.root().clone()),
        Some(Root::Other)
    );
    let a = row_bounds(&app, "A");
    let at = Point::new(a.x + 120.0, a.y + 15.0);
    app.press(at, mouse::Button::Right);
    let declared = app
        .declared()
        .expect("one right press opens the row's menu");
    assert_eq!(declared.source(), &Id::new("row-A"));
    assert_eq!(declared.invocation().entry, Entry::Pointer);
    let surfaces = app.surfaces();
    assert_eq!(surfaces.len(), 1, "one chain in the window: {surfaces:?}");
    // Its card's top-left corner is the pointer (the surface is its paint
    // box, the shadow round it)
    let inset = crate::popup_surface::shadow_padding();
    assert!(
        (surfaces[0].x + inset.left - at.x).abs() <= 1.5
            && (surfaces[0].y + inset.top - at.y).abs() <= 1.5,
        "the menu opens at the pointer: {surfaces:?} at {at:?}"
    );
    // A right press elsewhere on the row opens it there instead
    let again = Point::new(a.x + 20.0, a.y + 30.0);
    app.press(again, mouse::Button::Right);
    let surfaces = app.surfaces();
    assert_eq!(surfaces.len(), 1);
    assert!(
        (surfaces[0].x - again.x).abs() <= 12.0,
        "{surfaces:?} at {again:?}"
    );
    // Choosing an item acts on the row it was opened on, and closes it
    app.press(app.menu_row("Copy").center(), mouse::Button::Left);
    assert_eq!(app.app, [Message::Chose("Copy A".into())]);
    assert!(app.is_closed());
}

#[test]
fn the_menu_keeps_to_the_row_it_was_opened_on_when_the_rows_move() {
    let mut app = App::new(Rows::default());
    let a = row_bounds(&app, "A");
    app.press(a.center(), mouse::Button::Right);
    assert!(app.declared().is_some());
    // B comes first now: the menu follows A
    app.rows.swapped = true;
    app.frame();
    let moved = row_bounds(&app, "A");
    assert!(moved.y > a.y, "A has moved down");
    let surfaces = app.surfaces();
    assert!(
        surfaces[0].y >= moved.y,
        "the menu follows A: {surfaces:?} {moved:?}"
    );
    app.press(app.menu_row("Rename").center(), mouse::Button::Left);
    assert_eq!(app.app, [Message::Chose("Rename A".into())]);
}

/// A row that leaves takes its menu with it, though its neighbour then
/// stands in its place
#[test]
fn a_menu_whose_row_leaves_closes_rather_than_act_on_the_row_in_its_place() {
    let mut app = App::new(Rows::default());
    let place = row_bounds(&app, "A");
    app.press(place.center(), mouse::Button::Right);
    assert!(app.declared().is_some());
    app.rows.without_a = true;
    app.frame();
    assert_eq!(row_bounds(&app, "B"), place, "B is in A's place");
    assert!(app.is_closed(), "A's menu closed rather than act on B");
    assert!(app.app.is_empty());
}

/// An app may know its rows by their place, so that when one leaves, the
/// messages of the rows after it change and nothing they show does. The
/// open menu of such a row sends what the row's menu sends now.
#[test]
fn the_menu_of_a_row_whose_neighbour_leaves_still_acts_on_its_own_row() {
    let mut app = App::new(Rows {
        by_place: true,
        ..Rows::default()
    });
    app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
    app.rows.without_a = true;
    app.frame();
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
    app.press(app.menu_row("Copy").center(), mouse::Button::Left);
    assert_eq!(
        app.app,
        [Message::Chose("Copy 0".into())],
        "B is the row at 0 now"
    );
}

/// The start of row B, where a source inside the row stands
fn inside_b(app: &App) -> Point {
    let b = row_bounds(app, "B");
    Point::new(b.x + 10.0, b.y + 10.0)
}

/// A source whose menu is empty has none: the press is for the menu round it
#[test]
fn an_empty_menu_lets_the_menu_round_it_open() {
    let mut app = App::new(Rows {
        inner: Inner::Empty,
        ..Rows::default()
    });
    app.press(inside_b(&app), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
    assert_eq!(app.window.menu_mistakes(), [], "and it is no mistake");
}

/// A menu declared in a message type the window was not told of cannot be
/// opened. The window says which it is, whether or not it is pressed, and a
/// press on it does what a press where there is no menu does.
#[test]
fn a_menu_in_a_type_the_window_does_not_take_is_reported() {
    for inner in [Inner::Foreign, Inner::ForeignButton] {
        let mut app = App::new(Rows::default());
        assert_eq!(app.window.menu_mistakes(), []);
        app.rows.inner = inner;
        app.frame();
        let mistakes = app.window.menu_mistakes();
        let mut sources = Vec::new();
        for mistake in mistakes {
            let MenuMistake::ForeignMessages {
                source,
                declared,
                taken,
            } = mistake
            else {
                panic!("{mistake:?}");
            };
            assert!(declared.ends_with("Inside"), "{declared}");
            assert!(taken.ends_with("Message"), "{taken}");
            sources.push(source);
        }
        assert_eq!(sources, [Id::new("inner-A"), Id::new("inner-B")]);
        if inner == Inner::Foreign {
            app.press(inside_b(&app), mouse::Button::Right);
            assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
        } else {
            app.press(inside_b(&app), mouse::Button::Left);
            assert!(app.is_closed());
        }
        assert!(app.app.is_empty());
        app.rows.inner = Inner::None;
        app.frame();
        assert_eq!(app.window.menu_mistakes(), [], "the view is mended");
    }
}

/// Two rows that declare a menu under one identity are reported, from the
/// view in which they come to share it to the view in which they do not
#[test]
fn two_sources_that_share_an_identity_are_reported() {
    for held in [Held::Column, Held::Forms, Held::Kept, Held::PopUp] {
        let mut app = App::new(Rows {
            held,
            twins: true,
            ..Rows::default()
        });
        assert_eq!(app.shared(), [Id::new("row-A")], "{held:?}");
        app.rows.twins = false;
        app.frame();
        assert_eq!(app.shared(), [], "{held:?}");
        app.rows.twins = true;
        app.frame();
        assert_eq!(app.shared(), [Id::new("row-A")], "later, {held:?}");
    }
}

/// One source is never two, however often it is laid out, traversed or
/// made: while its menu opens, is open and closes again, while the window
/// goes from one form of the view to another, and when it moves in the view
#[test]
fn one_source_is_not_reported_however_it_is_shown() {
    for held in [Held::Column, Held::Forms, Held::Kept, Held::PopUp] {
        let mut app = App::new(Rows {
            held,
            ..Rows::default()
        });
        app.focus(Id::new("button-B"));
        assert_eq!(app.shared(), [], "shown, {held:?}");
        app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
        // A menu does not open from what a pop-up of the toolkit's holds
        assert_eq!(app.is_closed(), held == Held::PopUp, "{held:?}");
        assert_eq!(app.shared(), [], "its menu open, {held:?}");
        app.size = Size::new(1000.0, 500.0);
        app.frame();
        assert_eq!(app.shared(), [], "in a wider window, {held:?}");
        app.rows.swapped = true;
        app.frame();
        assert_eq!(app.shared(), [], "moved, {held:?}");
        app.key(keyboard::key::Named::Escape, keyboard::Modifiers::empty());
        assert!(app.is_closed());
        assert_eq!(app.shared(), [], "its menu closed, {held:?}");
        app.size = SIZE;
        app.frame();
        assert_eq!(app.shared(), [], "in a narrower window, {held:?}");
    }
}

/// There is one builder of a menu's cards: a menu that the app provides has
/// the cards, the rows and the messages of the same menu declared
#[test]
fn a_declared_menu_and_a_provided_one_are_the_same_cards() {
    let opened = |provided: bool| {
        let mut app = App::new(Rows {
            provided,
            ..Rows::default()
        });
        app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
        assert_eq!(app.declared().is_some(), !provided);
        assert_eq!(app.window.chain().is_some(), provided);
        let shown = (app.surfaces(), app.menu_row("Copy"), app.menu_row("Rename"));
        assert_eq!(shown.0.len(), 1);
        app.press(shown.2.center(), mouse::Button::Left);
        assert!(app.is_closed());
        (shown, app.app)
    };
    let (declared, provided) = (opened(false), opened(true));
    assert_eq!(declared, provided);
    assert_eq!(declared.1, [Message::Chose("Rename A".into())]);
}

#[test]
fn shift_f10_opens_the_menu_of_the_focused_control_at_it() {
    let mut app = App::new(Rows::default());
    app.focus(Id::new("button-B"));
    let button = app.focused_bounds().expect("B's button has the focus");
    app.key(keyboard::key::Named::F10, keyboard::Modifiers::SHIFT);
    let declared = app
        .declared()
        .expect("Shift+F10 opens the focused row's menu");
    assert_eq!(declared.source(), &Id::new("row-B"));
    assert_eq!(declared.invocation().entry, Entry::Keyboard);
    let surfaces = app.surfaces();
    assert!(
        // The surfaces are paint boxes, their shadow round the card
        (surfaces[0].y - (button.y + button.height)).abs() <= 12.0
            && (surfaces[0].x - button.x).abs() <= 12.0,
        "below the focused control: {surfaces:?} {button:?}"
    );
    app.key(keyboard::key::Named::Escape, keyboard::Modifiers::empty());
    assert!(app.is_closed());
    // The Menu key too
    app.focus(Id::new("button-A"));
    app.key(
        keyboard::key::Named::ContextMenu,
        keyboard::Modifiers::empty(),
    );
    assert_eq!(
        app.declared().map(|d| d.source().clone()),
        Some(Id::new("row-A"))
    );
}

#[test]
fn an_open_menu_shows_what_its_source_declares_now() {
    let mut app = App::new(Rows::default());
    app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
    let _ = app.menu_row("Copy");
    app.rows.label = Some("Copy all".into());
    app.frame();
    app.frame();
    assert!(app.declared().is_some(), "still open");
    let _ = app.menu_row("Copy all");
    app.press(app.menu_row("Copy all").center(), mouse::Button::Left);
    assert_eq!(app.app, [Message::Chose("Copy all A".into())]);
}

#[test]
fn a_press_a_marker_inside_takes_still_opens_the_surrounding_menu() {
    let mut app = App::new(Rows::default());
    let b = row_bounds(&app, "B");
    // The marker sits after the row's name, before its button
    let marker = Point::new(b.x + 300.0 - 30.0 - 20.0, b.y + 10.0);
    app.press(marker, mouse::Button::Right);
    assert!(
        app.app.contains(&Message::Chose("marked".into())),
        "the marker told the app"
    );
    assert_eq!(
        app.declared().map(|declared| declared.source().clone()),
        Some(Id::new("row-B")),
        "and the row's menu opened for it"
    );
}

#[test]
fn a_provided_context_root_opens_what_the_app_says_at_the_pointer() {
    let mut app = App::new(Rows::default());
    let picked = app.visible(&Id::new("picked")).expect("the area");
    app.press(picked.center(), mouse::Button::Right);
    assert_eq!(
        app.window.chain().map(|chain| chain.root().clone()),
        Some(Root::Other)
    );
    assert_eq!(
        app.window.chain().map(|chain| chain.entry()),
        Some(Entry::Pointer)
    );
}

/// What a menu may hold, an app's value: its end comes back to the window
struct ComesBack(Context, Rc<std::cell::Cell<usize>>);

impl Drop for ComesBack {
    fn drop(&mut self) {
        drop(self.0.open.borrow_mut());
        self.1.set(self.1.get() + 1);
    }
}

/// The declaration of the open menu holds an app's values, and is dropped
/// with nothing borrowed: when its source declares it again, when another
/// menu opens in its place, and when the menu has closed
#[test]
fn a_declaration_that_is_replaced_is_dropped_with_nothing_borrowed() {
    let mut app = App::new(Rows::default());
    let ended = Rc::new(std::cell::Cell::new(0));
    let keep_one = |app: &App| {
        let context = &app.window.context;
        let kept = ComesBack(context.clone(), ended.clone());
        context.declare(Some(Id::new("row-A")), Some(Rc::new(kept)));
    };
    app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
    assert!(app.declared().is_some());
    keep_one(&app);
    app.frame();
    assert_eq!(ended.get(), 1, "its source declared it again");

    keep_one(&app);
    let context = &app.window.context;
    context.declare(Some(Id::new("row-B")), None);
    assert_eq!(ended.get(), 2, "another menu opened");

    keep_one(&app);
    app.window.close();
    drop(view(&app.window, &app.rows));
    assert_eq!(ended.get(), 3, "the menu had closed");
}

/// A menu bar's root, an app's value: that it is copied, and that it is
/// dropped, both come back to the window
struct BarRoot(Context, Rc<std::cell::Cell<usize>>);

impl BarRoot {
    fn come_back(&self) {
        drop(self.0.queue.borrow_mut());
        drop(self.0.first_menu.borrow_mut());
        self.1.set(self.1.get() + 1);
    }
}

impl Clone for BarRoot {
    fn clone(&self) -> Self {
        self.come_back();
        Self(self.0.clone(), self.1.clone())
    }
}

impl Drop for BarRoot {
    fn drop(&mut self) {
        self.come_back();
    }
}

/// What F10 opens holds the app's root: the root is copied when F10 opens
/// it, and dropped when the next traversal begins, with nothing borrowed
#[test]
fn the_first_menus_root_is_copied_and_dropped_with_nothing_borrowed() {
    let context = Context::default();
    let came = Rc::new(std::cell::Cell::new(0));
    let binding: Binding<'_, ()> = Binding {
        context: context.clone(),
        publish: Rc::new(|_| None),
        activation: None,
        chain_without_panels: None,
        keyboard_open: false,
    };
    let root = BarRoot(context.clone(), came.clone());
    let opener: FirstMenu = Rc::new(move || Box::new(root.clone()));
    context.first_menu.replace(Some(opener));
    assert!(binding.open_first_menu());
    assert_eq!(came.get(), 1, "copied");
    binding.begin();
    assert_eq!(came.get(), 2, "dropped");
    // The copy queued holds the window's queue, as no app's root does
    let queued = context.queue.take();
    drop(queued);
}
