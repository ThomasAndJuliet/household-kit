// SPDX-License-Identifier: GPL-3.0-only
//! Menus that sources declare, under a window root, through the native
//! runtime: a row's right-click menu and a button's menu are the window's
//! one chain, opened at the pointer (or, from the keyboard, at the focused
//! control), built from what their source declares now, and acting on the
//! target they were opened on.

use super::*;
use crate::layout::Side;
use crate::menu::{Menu, MenuItem, MenuMark};
use crate::popup::{FocusProbe, FrozenClock, Panel};
use crate::scroll_list::{
    Estimate, EstimateClass, ItemSpec, ListChild, ListState, Reveal, scroll_list,
};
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
    let item = |label: &str| {
        MenuItem::new(
            label.to_string(),
            Message::Chose(format!("{label} {target}")),
        )
    };
    if rows.empty {
        return Menu::new();
    }
    let menu = Menu::new().item(item(&copy)).item(item("Rename"));
    if !rows.full {
        return menu;
    }
    let pinned = MenuItem {
        mark: Some(MenuMark::Check(true)),
        ..item("Pinned")
    };
    menu.item(pinned)
        .folder("Move", Menu::new().item(item("Up")).item(item("Down")))
        .more("Show more", Menu::new().item(item("Archive")))
}

/// The window's state as the app has it
#[derive(Clone, Default, Hash)]
struct Rows {
    /// The two rows in the other order
    swapped: bool,
    /// Row A has left
    without_a: bool,
    /// What the rows' messages name is the row's place now, not the row
    by_place: bool,
    /// What row A's Copy says now
    label: Option<String>,
    /// The rows' menus have become empty
    empty: bool,
    /// The rows' menus have a mark, a submenu and a row that shows the rest
    full: bool,
    /// Row A's menu is provided by the app, not declared by the row
    provided: bool,
    /// What stands at the start of each row
    inner: Inner,
    /// At the start of each row, in what `inner` puts there, is a control that
    /// asks for a menu
    asks: bool,
    /// Row B declares its menu under row A's identity
    twins: bool,
    /// What the rows are held in
    held: Held,
    /// The pop-up the rows are in takes Tab, and gives button A the focus
    takes_tab: bool,
    /// Beside the rows, where a form has the room for it ([`Held::Forms`]),
    /// stands a source whose menu is of a type the window does not take
    beside: bool,
}

/// What the rows are held in, each of which has a widget in it laid out,
/// traversed or kept in a way of its own
#[derive(Clone, Copy, Debug, Default, PartialEq, Hash)]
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
    /// A view of the kit's, whose parts are made while it is laid out, and
    /// measured first
    View,
    /// The first item of a list that builds only what is near its view
    List,
    /// A modal pop-up of the toolkit's, as an application's dialog is, which
    /// lays out what it shows once the window has an event, and traverses it
    /// again at each step of one
    PopUp,
    /// Such a pop-up over another
    PopUpOverAnother,
}

impl Held {
    const ALL: [Self; 7] = [
        Self::Column,
        Self::Forms,
        Self::Kept,
        Self::View,
        Self::List,
        Self::PopUp,
        Self::PopUpOverAnother,
    ];

    /// Whether the rows are laid out with the window's first event, and not
    /// before it
    fn is_over_the_view(self) -> bool {
        matches!(self, Self::PopUp | Self::PopUpOverAnother)
    }
}

/// A source at the start of a row, inside the row's own menu
#[derive(Clone, Copy, Debug, Default, PartialEq, Hash)]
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
    /// A right-click menu of its own
    Own,
    /// A button's menu
    Button,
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
            MenuPlace::At(invocation.region),
        ),
    }
}

/// Where in its row the control is that asks for a menu: not at its corner, so
/// that a menu placed from the row is not one placed from the control
const IN_ROW: Vector = Vector::new(12.0, 8.0);

/// A button named `dots-{name}` that asks for a menu, and does not know of any
fn asking<'a, M: 'a>(rows: &Rows, name: &str) -> Element<'a, M> {
    let padding = cosmic::iced::Padding {
        top: IN_ROW.y,
        left: IN_ROW.x,
        ..cosmic::iced::Padding::ZERO
    };
    let control = control_asking(rows, name);
    native::container(control).padding(padding).into()
}

fn control_asking<'a, M: 'a>(rows: &Rows, name: &str) -> Element<'a, M> {
    let button = native::button(native::space().width(40).height(20))
        .padding(0)
        .on_press(Toggle);
    match rows.held {
        Held::Kept => crate::window::menu_control(button),
        _ => {
            let named = crate::popup::focus_target(format!("dots-{name}"), button);
            crate::window::menu_control(named.on_activate(Toggle))
        }
    }
}

fn inner<'a>(rows: &Rows, name: &str) -> Element<'a, Message> {
    let source = Id::new(format!("inner-{name}"));
    fn space<'a, M: 'a>(rows: &Rows, name: &str) -> Element<'a, M> {
        if rows.asks {
            asking(rows, name)
        } else {
            native::space().width(40).height(20).into()
        }
    }
    let menu = || Menu::new().item(MenuItem::new("Inside", Inside));
    let own = || {
        let chosen = Message::Chose(format!("Inside {name}"));
        Menu::new().item(MenuItem::new("Inside", chosen))
    };
    match rows.inner {
        Inner::None => space(rows, name),
        Inner::Empty => crate::window::context_menu(source, Menu::new(), space(rows, name)),
        Inner::Foreign => crate::window::context_menu(source, menu(), space(rows, name))
            .map(|Inside| Message::Chose("inside".into())),
        Inner::ForeignButton => {
            let button = native::button(space(rows, name))
                .padding(0)
                .on_press(Toggle);
            crate::window::menu_button(source, menu(), button)
                .map(|Inside| Message::Chose("inside".into()))
        }
        Inner::Own => crate::window::context_menu(source, own(), space(rows, name)),
        Inner::Button => {
            let button = native::button(space(rows, name))
                .padding(0)
                .on_press(Toggle);
            let button = crate::popup::focus_target(source.clone(), button).on_activate(Toggle);
            crate::window::menu_button(source, own(), button)
        }
    }
}

fn row<'a>(rows: &Rows, name: &'static str, place: usize) -> Element<'a, Message> {
    let button = native::button(native::space().width(30).height(20))
        .padding(0)
        .on_press(Message::Chose(format!("Pressed {name}")));
    let button = match rows.held {
        Held::Kept => button.into(),
        _ => crate::popup::focus_target(format!("button-{name}"), button).into(),
    };
    let content = native::row(vec![
        inner(rows, name),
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

fn view<'w>(
    window: &'w WindowUi<Root>,
    rows: &Rows,
    list: &'w ListState<usize>,
) -> Element<'w, Ev> {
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
        held(rows, list, shown),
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
fn held<'w>(
    rows: &Rows,
    list: &'w ListState<usize>,
    shown: impl Fn() -> Element<'static, Message> + Clone + 'static,
) -> Element<'w, Message> {
    use crate::layout::{Level, Stage, child, stages};
    match rows.held {
        Held::Column => shown(),
        Held::Forms => {
            let (wide, beside) = (shown.clone(), rows.beside);
            let wide = child(move |_| {
                let space = native::space().width(500);
                let menu = Menu::new().item(MenuItem::new("Inside", Inside));
                let beside = if beside {
                    crate::window::context_menu(Id::new("beside"), menu, space)
                        .map(|Inside| Message::Chose("inside".into()))
                } else {
                    space.into()
                };
                native::row(vec![wide(), beside]).into()
            });
            stages(vec![
                Stage::new(Level::Preferred, wide),
                Stage::new(Level::Strong, child(move |_| shown())),
            ])
            .into()
        }
        Held::Kept => native::lazy(rows.clone(), move |_| shown()).into(),
        Held::View => {
            let rows = ShownRows {
                rows: rows.clone(),
                shown,
            };
            let part = crate::view::column(crate::spacing::Kind::GroupSeparate, [rows.into()]);
            crate::view::stages([] as [crate::view::Part<'_, Message>; 0], part).into()
        }
        Held::List => {
            // Its revision says when what an item shows has changed
            let revision = {
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut hash = DefaultHasher::new();
                rows.hash(&mut hash);
                hash.finish()
            };
            let spec = |key| ItemSpec {
                key,
                revision,
                class: EstimateClass(0),
                gap: 0.0,
                shown: true,
                navigable: true,
            };
            let list = scroll_list(list).virtualised(true).items(
                revision,
                100,
                spec,
                |_| Estimate::Fixed { ems: 5.0 },
                |at| {
                    ListChild::new(if at == 0 {
                        shown()
                    } else {
                        native::space().width(300).height(80).into()
                    })
                },
            );
            native::container(Element::from(list)).height(100).into()
        }
        Held::PopUp if rows.takes_tab => {
            let content = shown();
            over_a_control(in_a_pop_up(Element::new(TakesTab { content })))
        }
        Held::PopUp => over_a_control(in_a_pop_up(shown())),
        Held::PopUpOverAnother => over_a_control(in_a_pop_up(in_a_pop_up(shown()))),
    }
}

/// `shown` in a modal pop-up of the toolkit's, whose place is that of its
/// own source, with a mark below it that is in no source of the pop-up's and
/// tells of a right press
fn in_a_pop_up<'a>(shown: Element<'a, Message>) -> Element<'a, Message> {
    let mark = Element::new(Claimer {
        content: native::space().width(300).height(40).into(),
    });
    let shown = native::column(vec![shown, mark]);
    cosmic::widget::popover(native::space().width(300).height(80))
        .modal(true)
        .position(cosmic::widget::popover::Position::Point(Point::ORIGIN))
        .popup(shown)
        .into()
}

/// `pop_up`, over a control of the window's view that opens a menu of the
/// application's own
fn over_a_control<'a>(pop_up: Element<'a, Message>) -> Element<'a, Message> {
    let covered = native::space().width(300).height(80);
    let covered = crate::window::trigger("covered", Root::Other, covered);
    native::stack(vec![covered, pop_up]).into()
}

/// The rows as a leaf of a view: a value, whose size is kept under it
struct ShownRows<F> {
    rows: Rows,
    shown: F,
}

impl<F> std::hash::Hash for ShownRows<F> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.rows.hash(state);
    }
}

impl<F: Fn() -> Element<'static, Message>> crate::view::Leaf<'static, Message> for ShownRows<F> {
    fn view(&self, _: crate::layout::Level) -> Element<'static, Message> {
        (self.shown)()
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

/// What moves the focus at Tab itself, as a group of controls does
/// ([`focus_regions`](crate::window::focus_regions))
struct TakesTab<'a> {
    content: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for TakesTab<'_> {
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
        let content = self.content.as_widget_mut();
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Tab),
            ..
        }) = event
        {
            let mut focus = operation::focusable::focus::<()>(Id::new("button-A"));
            content.operate_in(&mut tree.children, layout, renderer, &mut focus);
            shell.capture_event();
            return;
        }
        content.update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
}

struct App {
    /// The delay before information shows passes only as the test says
    _clock: FrozenClock,
    window: WindowUi<Root>,
    rows: Rows,
    list: ListState<usize>,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    app: Vec<Message>,
    actions: Vec<WindowAction<Root>>,
    /// The window's size
    size: Size,
}

const SIZE: Size = Size::new(600.0, 500.0);

const CLICK: [Event; 2] = [
    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
];

fn key_pressed(key: keyboard::key::Named, modifiers: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: keyboard::Key::Named(key),
        key: keyboard::Key::Named(key),
        modifiers,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        text: None,
        repeat: false,
    })
}

fn redraw() -> Event {
    Event::Window(native_window::Event::RedrawRequested(Instant::now()))
}

impl App {
    fn new(rows: Rows) -> Self {
        let mut app = Self::unbuilt(rows);
        app.frame();
        app
    }

    /// The app before its first view
    fn unbuilt(rows: Rows) -> Self {
        Self {
            _clock: FrozenClock::new(),
            window: WindowUi::new(crate::window::fixture::icon),
            rows,
            list: ListState::new(),
            renderer: renderer(),
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            app: Vec::new(),
            actions: Vec::new(),
            size: SIZE,
        }
    }

    fn send(&mut self, events: &[Event]) {
        let mut published = Vec::new();
        {
            let root = view(&self.window, &self.rows, &self.list);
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
            self.redraw();
        }
    }

    /// One view, given one event that asks nothing of it
    fn redraw(&mut self) {
        self.send(&[redraw()]);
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
        self.send(&[key_pressed(key, modifiers)]);
        self.frame();
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let root = view(&self.window, &self.rows, &self.list);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
        ui.operate(&self.renderer, operation);
        self.cache = Some(ui.into_cache());
    }

    fn focus(&mut self, id: Id) {
        self.operate(&mut operation::focusable::focus::<()>(id));
        self.frame();
    }

    fn focused(&mut self) -> Option<Id> {
        let mut probe = FocusProbe::default();
        self.operate(&mut probe);
        probe.focused
    }

    fn focused_bounds(&mut self) -> Option<Rectangle> {
        let mut probe = FocusProbe::default();
        self.operate(&mut probe);
        probe.focused_bounds()
    }

    fn declared(&self) -> Option<Declared<'_>> {
        self.window.declared()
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

    /// The open menu's card, without the shadow round it
    fn card(&self) -> Rectangle {
        let shadow = crate::popup_surface::shadow_padding();
        let surface = self.surfaces()[0];
        Rectangle {
            x: surface.x + shadow.left,
            y: surface.y + shadow.top,
            width: surface.width - shadow.left - shadow.right,
            height: surface.height - shadow.top - shadow.bottom,
        }
    }

    /// The open menu's row labelled `label`
    fn menu_row(&self, label: &str) -> Rectangle {
        let key = crate::menu_surface::row_key(label, false, 0);
        self.menu_row_of(&[], key)
            .unwrap_or_else(|| panic!("the menu's {label} is shown"))
    }

    /// The row `key` of the open menu's submenu at `path`
    fn menu_row_of(&self, path: &[usize], key: usize) -> Option<Rectangle> {
        let namespace = match self.window.declared() {
            Some(declared) => format!("declared-{:?}", declared.source()),
            None => "provided".to_string(),
        };
        self.visible(&crate::menu_surface::row_id(&namespace, path, key))
    }

    /// Every text that the window draws, with its box
    fn texts(&mut self) -> Vec<(String, Rectangle)> {
        let mut texts = Texts::default();
        self.operate(&mut texts);
        texts.0
    }
}

#[derive(Default)]
struct Texts(Vec<(String, Rectangle)>);

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.push((text.to_string(), bounds));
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
    assert_eq!(declared.entry(), Entry::Pointer);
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

/// The middle of the control at the start of the row `name`
fn asks_at(app: &App, name: &str) -> Point {
    row_bounds(app, name).position() + IN_ROW + Vector::new(20.0, 10.0)
}

fn source_of(app: &App) -> Option<Id> {
    app.declared().map(|declared| declared.source().clone())
}

/// A row's control has no menu and no identity of its own. Its press opens the
/// row's menu, at the control, and closes it; the control has the focus then,
/// though it was the pointer that opened the menu.
#[test]
fn a_control_opens_and_closes_the_menu_of_the_row_it_is_in() {
    for held in Held::ALL {
        let mut app = App::new(Rows {
            held,
            asks: true,
            ..Rows::default()
        });
        let row = row_bounds(&app, "A");
        let control = asks_at(&app, "A");
        app.press(control, mouse::Button::Left);
        assert_eq!(source_of(&app), Some(Id::new("row-A")), "{held:?}");
        let card = app.card();
        let below = row.position() + IN_ROW + Vector::new(0.0, 20.0);
        assert_eq!(card.position(), below, "{held:?}: at the control's corner");
        app.press(control, mouse::Button::Left);
        assert!(app.is_closed(), "{held:?}: its second press closes it");
        if held != Held::Kept {
            assert_eq!(app.focused(), Some(Id::new("dots-A")), "{held:?}");
        }
        app.press(control, mouse::Button::Left);
        app.press(app.menu_row("Copy").center(), mouse::Button::Left);
        assert_eq!(app.app, [Message::Chose("Copy A".into())], "{held:?}");
        assert!(app.is_closed(), "{held:?}");
        if held != Held::Kept {
            assert_eq!(app.focused(), Some(Id::new("dots-A")), "{held:?}");
        }
    }
}

/// While one row's menu is open, the control of another opens that row's in
/// one press, and has the focus once it closes. So does the control of a menu
/// of the app's own.
#[test]
fn a_control_opens_its_menu_in_place_of_the_one_that_is_open() {
    for held in Held::ALL {
        let mut app = App::new(Rows {
            held,
            asks: true,
            ..Rows::default()
        });
        // The lower row's first: a card stands below its control
        app.press(asks_at(&app, "B"), mouse::Button::Left);
        app.press(asks_at(&app, "A"), mouse::Button::Left);
        assert_eq!(source_of(&app), Some(Id::new("row-A")), "{held:?}");
        app.key(keyboard::key::Named::Escape, keyboard::Modifiers::default());
        assert!(app.is_closed(), "{held:?}");
        if held != Held::Kept {
            assert_eq!(app.focused(), Some(Id::new("dots-A")), "{held:?}");
        }
    }
    let mut app = App::new(Rows {
        asks: true,
        ..Rows::default()
    });
    let other = app.visible(&Id::new("other")).unwrap().center();
    app.press(asks_at(&app, "A"), mouse::Button::Left);
    assert_eq!(source_of(&app), Some(Id::new("row-A")));
    app.press(other, mouse::Button::Left);
    assert_eq!(
        app.window.chain().map(|chain| chain.root().clone()),
        Some(Root::Other)
    );
    app.press(other, mouse::Button::Left);
    assert!(app.is_closed());
    assert_eq!(app.focused(), Some(Id::new("other")));
}

/// From the keyboard, a control's menu is entered at its first row, and the
/// control has the focus again once it closes
#[test]
fn a_control_opens_its_rows_menu_by_key() {
    let none = keyboard::Modifiers::default();
    let mut app = App::new(Rows {
        asks: true,
        ..Rows::default()
    });
    app.focus(Id::new("dots-B"));
    app.key(keyboard::key::Named::Enter, none);
    let declared = app.declared().expect("Enter opens the menu");
    assert_eq!(declared.source(), &Id::new("row-B"));
    assert_eq!(declared.entry(), Entry::Keyboard);
    app.key(keyboard::key::Named::ArrowDown, none);
    app.key(keyboard::key::Named::Enter, none);
    assert_eq!(app.app, [Message::Chose("Rename B".into())]);
    assert!(app.is_closed());
    assert_eq!(app.focused(), Some(Id::new("dots-B")));
}

/// The key that opened a menu may still be held down. Its repeats choose
/// nothing, and go no further than the menu
#[test]
fn a_held_key_opens_a_menu_and_does_no_more() {
    let none = keyboard::Modifiers::default();
    let mut app = App::new(Rows {
        asks: true,
        ..Rows::default()
    });
    for key in [
        keyboard::Key::Named(keyboard::key::Named::Enter),
        keyboard::Key::Character(" ".into()),
    ] {
        app.focus(Id::new("dots-B"));
        for repeat in [false, true, true] {
            app.send(&[crate::switch_tests::key(key.clone(), none, repeat)]);
            app.frame();
            assert_eq!(source_of(&app), Some(Id::new("row-B")), "{key:?}, {repeat}");
        }
        assert!(app.app.is_empty(), "{key:?}: {:?}", app.app);
        app.key(keyboard::key::Named::Escape, none);
    }
}

/// A menu that the pointer opened gives no row the focus, since nothing would
/// show it: Enter and Space choose nothing. Down goes to the first row and Up
/// to the last, and from there on the keys act
#[test]
fn a_menu_opened_by_the_pointer_has_no_target_until_an_arrow_gives_it_one() {
    use keyboard::key::Named;
    let none = keyboard::Modifiers::default();
    for (arrow, chosen) in [
        (Named::ArrowDown, "Copy B"),
        (Named::ArrowUp, "Rename B"),
        (Named::Home, "Copy B"),
        (Named::End, "Rename B"),
    ] {
        for button in [mouse::Button::Left, mouse::Button::Right] {
            let mut app = App::new(Rows {
                asks: true,
                ..Rows::default()
            });
            let at = asks_at(&app, "B");
            app.press(at, button);
            assert_eq!(source_of(&app), Some(Id::new("row-B")));
            assert_eq!(app.focused(), None, "{button:?}");
            for key in [
                keyboard::Key::Named(Named::Enter),
                keyboard::Key::Character(" ".into()),
                keyboard::Key::Named(Named::ArrowRight),
            ] {
                app.send(&[crate::switch_tests::key(key.clone(), none, false)]);
                app.frame();
                assert!(app.app.is_empty(), "{key:?}: {:?}", app.app);
                assert_eq!(source_of(&app), Some(Id::new("row-B")), "{key:?}");
            }
            app.key(arrow, none);
            assert!(app.focused().is_some(), "{arrow:?}");
            app.key(Named::Enter, none);
            assert_eq!(app.app, [Message::Chose(chosen.into())], "{arrow:?}");
        }
    }
}

/// A press asks the nearest source that has a menu to open. One whose menu is
/// empty, or in a type the window does not take, is passed over, by a
/// control's press as by a right press; and where none is left, a control
/// opens nothing.
#[test]
fn a_control_is_answered_by_the_nearest_source_that_has_a_menu() {
    for (inner, answers) in [
        (Inner::None, "row-B"),
        (Inner::Empty, "row-B"),
        (Inner::Foreign, "row-B"),
        (Inner::ForeignButton, "row-B"),
        (Inner::Own, "inner-B"),
        (Inner::Button, "inner-B"),
    ] {
        let mut app = App::new(Rows {
            inner,
            asks: true,
            ..Rows::default()
        });
        let control = asks_at(&app, "B");
        app.press(control, mouse::Button::Left);
        assert_eq!(source_of(&app), Some(Id::new(answers)), "{inner:?}");
        app.press(control, mouse::Button::Left);
        assert!(app.is_closed(), "{inner:?}");
    }
    let mut app = App::new(Rows {
        asks: true,
        empty: true,
        ..Rows::default()
    });
    app.press(asks_at(&app, "A"), mouse::Button::Left);
    assert!(app.is_closed(), "no source has a menu");
}

/// A right press and the press of a control find the nearest source that has a
/// menu in two ways: the one as the event comes back out through the sources,
/// the other as the window is traversed. At one spot they find the same,
/// whatever source lies between that has none to open.
#[test]
fn a_right_press_and_a_controls_find_the_same_source() {
    for held in Held::ALL {
        for inner in [Inner::None, Inner::Empty, Inner::Foreign, Inner::Own] {
            let mut app = App::new(Rows {
                held,
                inner,
                asks: true,
                ..Rows::default()
            });
            let at = asks_at(&app, "B");
            let found = [mouse::Button::Left, mouse::Button::Right].map(|button| {
                app.press(at, button);
                let source = source_of(&app);
                app.key(keyboard::key::Named::Escape, keyboard::Modifiers::default());
                assert!(app.is_closed(), "{held:?} {inner:?}");
                source
            });
            let nearest = if inner == Inner::Own {
                "inner-B"
            } else {
                "row-B"
            };
            let nearest = Some(Id::new(nearest));
            assert_eq!(found, [nearest.clone(), nearest], "{held:?} {inner:?}");
        }
    }
}

/// The menu of a control goes where the control goes, in the first view in
/// which that is so
#[test]
fn a_controls_menu_stays_at_the_control() {
    for held in Held::ALL {
        let mut app = App::new(Rows {
            held,
            asks: true,
            ..Rows::default()
        });
        app.press(asks_at(&app, "A"), mouse::Button::Left);
        let before = app.card();
        app.rows.swapped = true;
        app.redraw();
        let card = app.card();
        assert_eq!(source_of(&app), Some(Id::new("row-A")), "{held:?}");
        assert!(
            (card.y - before.y - 40.0).abs() <= 1.5,
            "{held:?}: {before:?} {card:?}"
        );
    }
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

/// The first view built after a change is the one the next press meets: a row
/// has arrived above, and the open menu already sends what its row, which is
/// new in its place, sends now
#[test]
fn a_press_in_the_first_view_after_a_row_arrives_acts_on_the_menus_own_row() {
    for held in Held::ALL {
        let mut app = App::new(Rows {
            held,
            by_place: true,
            without_a: true,
            ..Rows::default()
        });
        let row = row_bounds(&app, "B");
        app.press(row.center(), mouse::Button::Right);
        let copy = app.menu_row("Copy").center();
        app.rows.without_a = false;
        // The menu keeps to its row, which is one row further down
        app.cursor = mouse::Cursor::Available(copy + Vector::new(0.0, row.height));
        app.send(&CLICK);
        let sent = [Message::Chose("Copy 1".into())];
        assert_eq!(app.app, sent, "B is the row at 1 now, {held:?}");
        assert!(app.is_closed());
    }
}

/// So it is where a part comes to be kept (`lazy`) in the same view: the
/// toolkit makes what it keeps without comparing it with what was there
#[test]
fn a_press_in_the_first_view_that_keeps_a_part_acts_on_the_menus_own_row() {
    let mut app = App::new(Rows {
        by_place: true,
        without_a: true,
        ..Rows::default()
    });
    let row = row_bounds(&app, "B");
    app.press(row.center(), mouse::Button::Right);
    let copy = app.menu_row("Copy").center();
    app.rows.without_a = false;
    app.rows.held = Held::Kept;
    app.cursor = mouse::Cursor::Available(copy + Vector::new(0.0, row.height));
    app.send(&CLICK);
    assert_eq!(app.app, [Message::Chose("Copy 1".into())]);
}

/// So it is where the part that holds the source takes another form as the
/// window is widened, and the source in it is another widget
#[test]
fn an_open_menu_goes_on_in_the_first_view_of_another_form() {
    let mut app = App::new(Rows {
        held: Held::Forms,
        ..Rows::default()
    });
    app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
    app.rows.label = Some("Copy all".into());
    app.size = Size::new(1000.0, 500.0);
    app.redraw();
    assert!(app.declared().is_some(), "still open");
    app.cursor = mouse::Cursor::Available(app.menu_row("Copy all").center());
    app.send(&CLICK);
    assert_eq!(app.app, [Message::Chose("Copy all A".into())]);
}

/// A window laid out again with no new view built, at another size: the
/// form shown is another, its source is the same one, and the open menu
/// goes on
#[test]
fn an_open_menu_goes_on_when_its_view_is_laid_out_again() {
    let mut app = App::new(Rows {
        held: Held::Forms,
        ..Rows::default()
    });
    app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
    app.cursor = mouse::Cursor::Available(app.menu_row("Rename").center());
    let mut published = Vec::new();
    let cache = app.cache.take().unwrap_or_default();
    let root = view(&app.window, &app.rows, &app.list);
    let mut ui = UserInterface::build(root, SIZE, cache, &mut app.renderer);
    for event in std::iter::once(redraw()).chain(CLICK) {
        ui = ui.relayout(Size::new(1000.0, 500.0), &mut app.renderer);
        assert_eq!(app.window.menu_mistakes(), []);
        let _ = ui.update(
            &[event],
            app.cursor,
            &mut app.renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut published,
        );
    }
    let sent: Vec<_> = published
        .into_iter()
        .filter_map(|event| match event {
            UiEvent::Application(message) => Some(message),
            UiEvent::Internal(_) => None,
        })
        .collect();
    assert_eq!(sent, [Message::Chose("Rename A".into())]);
}

/// A source that is scrolled out of view, or that the list then does not
/// build at all, takes its menu with it
#[test]
fn a_menu_closes_when_its_source_is_scrolled_away() {
    let mut app = App::new(Rows {
        held: Held::List,
        ..Rows::default()
    });
    app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
    assert!(app.declared().is_some());
    drop(app.list.reveal::<()>(50, Reveal::Start { margin: 0.0 }));
    app.frame();
    assert_eq!(app.visible(&Id::new("row-B")), None, "out of view");
    assert!(app.is_closed());
    assert!(app.app.is_empty());
}

/// A menu whose rows have all gone is no menu, and closes
#[test]
fn an_open_menu_that_becomes_empty_closes() {
    let mut app = App::new(Rows::default());
    app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
    assert!(app.declared().is_some());
    app.rows.empty = true;
    app.redraw();
    assert!(app.is_closed());
    assert_eq!(app.window.menu_mistakes(), []);
}

/// One right press closes the menu that is open and opens that of the
/// source it is on
#[test]
fn a_right_press_on_another_source_opens_its_menu_in_place_of_the_open_one() {
    let mut app = App::new(Rows::default());
    let (a, b) = (row_bounds(&app, "A"), row_bounds(&app, "B"));
    app.press(Point::new(a.x + 200.0, a.y + 5.0), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-A"));
    app.press(Point::new(b.x + 60.0, b.y + 5.0), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
    assert_eq!(app.surfaces().len(), 1, "one chain in the window");
    app.press(app.menu_row("Copy").center(), mouse::Button::Left);
    assert_eq!(app.app, [Message::Chose("Copy B".into())]);
}

/// A window whose first view already has a menu open: its keys and its
/// target are there from that view on
#[test]
fn a_menu_open_in_the_windows_first_view_takes_its_keys() {
    let mut app = App::unbuilt(Rows::default());
    app.window.open(Root::Other, Entry::Keyboard);
    app.send(&[key_pressed(
        keyboard::key::Named::Enter,
        keyboard::Modifiers::empty(),
    )]);
    assert_eq!(app.app, [Message::Chose("Elsewhere".into())]);
    assert!(app.is_closed());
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

/// A source with a menu of its own inside another: a press on it opens its
/// own, and one beside it the menu round it
#[test]
fn a_source_inside_another_opens_its_own_menu() {
    let mut app = App::new(Rows {
        inner: Inner::Own,
        ..Rows::default()
    });
    app.press(inside_b(&app), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("inner-B"));
    app.press(app.menu_row("Inside").center(), mouse::Button::Left);
    assert_eq!(app.app, [Message::Chose("Inside B".into())]);
    let beside = inside_b(&app) + Vector::new(80.0, 0.0);
    app.press(beside, mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
}

/// A button's menu opens below it at a press and closes at the next, and a
/// key on the focused button opens it with its first row the keyboard's
/// target
#[test]
fn a_menu_button_opens_and_closes_its_menu() {
    let mut app = App::new(Rows {
        inner: Inner::Button,
        ..Rows::default()
    });
    let source = Id::new("inner-B");
    let button = app.visible(&source).expect("the button is shown");
    app.press(button.center(), mouse::Button::Left);
    assert_eq!(app.declared().unwrap().source(), &source);
    assert_eq!(app.surfaces().len(), 1);
    let row = app.menu_row("Inside");
    assert!(row.y >= button.y + button.height, "{row:?} {button:?}");
    app.press(button.center(), mouse::Button::Left);
    assert!(app.is_closed(), "the second press closes it");
    app.focus(source);
    app.key(keyboard::key::Named::Enter, keyboard::Modifiers::empty());
    assert!(app.declared().is_some(), "opened from the keyboard");
    assert!(app.app.is_empty());
    app.key(keyboard::key::Named::Enter, keyboard::Modifiers::empty());
    assert_eq!(app.app, [Message::Chose("Inside B".into())]);
    // A right press on it is for the row's menu: it has none of that kind
    app.press(button.center(), mouse::Button::Right);
    assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
}

/// The mistakes are there once a view is built, before it has any event: so
/// a test of an app's view builds it once and asks. What a pop-up of the
/// toolkit's shows is laid out with the window's first event, so where there
/// is one, the view is given an event first.
#[test]
fn a_view_built_once_says_its_mistakes() {
    let mistakes = |rows: Rows| {
        let event = rows.held.is_over_the_view().then(redraw);
        let mut app = App::unbuilt(rows);
        let root = view(&app.window, &app.rows, &app.list);
        let mut built = UserInterface::build(
            root,
            SIZE,
            user_interface::Cache::default(),
            &mut app.renderer,
        );
        if let Some(event) = event {
            let _ = built.update(
                &[event],
                app.cursor,
                &mut app.renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
        }
        let mistakes = app.window.menu_mistakes();
        drop(built);
        mistakes
    };
    for held in Held::ALL {
        let rows = Rows {
            held,
            ..Rows::default()
        };
        assert_eq!(mistakes(rows.clone()), [], "{held:?}");
        let shared = mistakes(Rows {
            twins: true,
            ..rows.clone()
        });
        let source = Id::new("row-A");
        assert_eq!(shared, [MenuMistake::SharedIdentity { source }], "{held:?}");
        let foreign = mistakes(Rows {
            inner: Inner::Foreign,
            ..rows
        });
        let sources: Vec<_> = foreign
            .iter()
            .filter_map(|mistake| match mistake {
                MenuMistake::ForeignMessages { source, .. } => Some(source.clone()),
                MenuMistake::SharedIdentity { .. } => None,
            })
            .collect();
        assert_eq!(
            sources,
            [Id::new("inner-A"), Id::new("inner-B")],
            "{held:?}"
        );
    }
}

/// A menu declared in a message type the window was not told of cannot be
/// opened. The window says which it is, whether or not it is pressed, and a
/// press on it is for the menu round it.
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
        let press = match inner {
            Inner::Foreign => mouse::Button::Right,
            _ => mouse::Button::Left,
        };
        app.press(inside_b(&app), press);
        assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
        app.window.close();
        assert!(app.app.is_empty());
        app.rows.inner = Inner::None;
        app.frame();
        assert_eq!(app.window.menu_mistakes(), [], "the view is mended");
    }
}

/// A form that is only measured, to find that it does not fit, declares
/// nothing: its mistake is one of the view once the window is wide enough
/// for it to be shown
#[test]
fn a_form_that_is_only_measured_declares_nothing() {
    let mut app = App::new(Rows {
        held: Held::Forms,
        beside: true,
        ..Rows::default()
    });
    assert_eq!(app.window.menu_mistakes(), []);
    app.size = Size::new(1000.0, 500.0);
    app.redraw();
    let mistakes = app.window.menu_mistakes();
    let [MenuMistake::ForeignMessages { source, .. }] = mistakes.as_slice() else {
        panic!("{mistakes:?}");
    };
    assert_eq!(source, &Id::new("beside"));
}

/// Two rows that declare a menu under one identity are reported, from the
/// view in which they come to share it to the view in which they do not
#[test]
fn two_sources_that_share_an_identity_are_reported() {
    for held in Held::ALL {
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
    for held in Held::ALL {
        let mut app = App::new(Rows {
            held,
            ..Rows::default()
        });
        app.focus(Id::new("button-B"));
        assert_eq!(app.shared(), [], "shown, {held:?}");
        app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
        assert!(!app.is_closed(), "{held:?}");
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

/// A menu opened in a pop-up of the toolkit's is a menu like any other: its
/// submenu opens beside it, at the pointer and from the keyboard, Escape
/// closes one level at a time, and a row of the submenu acts once
#[test]
fn a_menu_in_a_pop_up_opens_its_submenu() {
    use crate::menu_surface::row_key;
    use keyboard::key::Named;
    let (folder, up) = (row_key("Move", true, 0), row_key("Up", false, 0));
    for held in [Held::PopUp, Held::PopUpOverAnother] {
        let mut app = App::new(Rows {
            held,
            full: true,
            ..Rows::default()
        });
        app.press(row_bounds(&app, "B").center(), mouse::Button::Right);
        let row = app.menu_row_of(&[], folder).expect("the submenu's row");
        app.press(row.center(), mouse::Button::Left);
        assert_eq!(app.surfaces().len(), 2, "{held:?}");
        app.key(Named::Escape, keyboard::Modifiers::empty());
        assert_eq!(app.surfaces().len(), 1, "{held:?}");
        app.key(Named::ArrowRight, keyboard::Modifiers::empty());
        assert_eq!(app.surfaces().len(), 2, "{held:?}");
        let up = app.menu_row_of(&[folder], up).expect("the submenu");
        app.press(up.center(), mouse::Button::Left);
        assert_eq!(app.app, [Message::Chose("Up B".into())], "{held:?}");
        assert!(app.is_closed(), "{held:?}");
        assert!(app.visible(&Id::new("row-B")).is_some(), "{held:?}");
    }
}

/// A press on another source of the pop-up, while a menu is open there, opens
/// that one's: the menu closes and lets the press through to the pop-up. What
/// the pop-up covers is not asked
/// ([`a_press_in_a_pop_up_is_not_for_what_the_pop_up_covers`]).
#[test]
fn a_right_press_in_a_pop_up_opens_the_menu_of_another_source_there() {
    for held in [Held::PopUp, Held::PopUpOverAnother] {
        let mut app = App::new(Rows {
            held,
            ..Rows::default()
        });
        let (a, b) = (row_bounds(&app, "A"), row_bounds(&app, "B"));
        app.press(Point::new(a.x + 200.0, a.y + 5.0), mouse::Button::Right);
        assert_eq!(app.declared().unwrap().source(), &Id::new("row-A"));
        app.press(Point::new(b.x + 60.0, b.y + 5.0), mouse::Button::Right);
        assert_eq!(app.declared().unwrap().source(), &Id::new("row-B"));
        app.press(Point::new(590.0, 490.0), mouse::Button::Left);
        assert!(app.is_closed(), "a press beside it closes it, {held:?}");
        assert!(app.app.is_empty());
    }
}

/// What a pop-up covers has no part in a press on the pop-up. With a menu open
/// there, a press beside it only closes it, though a control of the window's
/// view that opens a menu lies under the pointer, or a source for a right
/// press.
#[test]
fn a_press_in_a_pop_up_is_not_for_what_the_pop_up_covers() {
    for held in [Held::PopUp, Held::PopUpOverAnother] {
        let mut app = App::new(Rows {
            held,
            ..Rows::default()
        });
        let (a, b) = (row_bounds(&app, "A"), row_bounds(&app, "B"));
        // The menu's card is to the right of all that is pressed
        let opened_at = Point::new(a.x + 290.0, a.y + 30.0);
        let button = Point::new(b.x + 275.0, b.y + 10.0);
        let mark = Point::new(b.x + 100.0, b.y + b.height + 20.0);
        // Both in one view: a named control in a pop-up does not keep over a
        // new view that it is pressed
        let press = |app: &mut App, at, button| {
            app.point(at);
            app.send(&[
                Event::Mouse(mouse::Event::ButtonPressed(button)),
                Event::Mouse(mouse::Event::ButtonReleased(button)),
            ]);
            app.frame();
        };
        for (at, pressed) in [(button, mouse::Button::Left), (mark, mouse::Button::Right)] {
            app.press(opened_at, mouse::Button::Right);
            assert_eq!(source_of(&app), Some(Id::new("row-A")), "{held:?}");
            press(&mut app, at, pressed);
            assert!(app.is_closed(), "{held:?} {pressed:?}");
            assert_eq!(app.app, [], "it goes no further, {held:?} {pressed:?}");
            press(&mut app, at, pressed);
            assert_eq!(app.app.len(), 1, "with no menu open it does, {held:?}");
            app.app.clear();
            app.window.close();
            app.frame();
        }
    }
}

/// Tab closes a menu, and the control that opened it has the focus before
/// anything else has the key: with nothing here to take the key it stays there,
/// and a window's own Tab moves on from it. A pop-up that takes the Tab puts
/// the focus where it says, and there it stays: it is not given back to the
/// control as the menu closes.
#[test]
fn tab_out_of_a_menu_goes_where_the_pop_up_that_takes_it_says() {
    for (takes_tab, focused) in [(false, "dots-B"), (true, "button-A")] {
        let mut app = App::new(Rows {
            held: Held::PopUp,
            asks: true,
            takes_tab,
            ..Rows::default()
        });
        app.press(asks_at(&app, "B"), mouse::Button::Left);
        assert_eq!(source_of(&app), Some(Id::new("row-B")));
        // An event in the same view as the Tab finds nothing left of it
        let tab = key_pressed(keyboard::key::Named::Tab, keyboard::Modifiers::default());
        app.send(&[tab, redraw()]);
        app.frame();
        assert!(app.is_closed());
        assert_eq!(app.focused(), Some(Id::new(focused)));
        // A menu closed by another key gives the focus back as ever
        app.press(asks_at(&app, "A"), mouse::Button::Left);
        app.key(keyboard::key::Named::Escape, keyboard::Modifiers::default());
        assert!(app.is_closed());
        assert_eq!(app.focused(), Some(Id::new("dots-A")));
    }
}

/// What a menu that Tab closed was opened from has no part in what comes
/// after. Here the next menu asked for is of a row that is gone in the next
/// view: it closes with nothing shown, and nothing of the first has the focus.
#[test]
fn a_menu_left_by_tab_has_no_part_in_the_focus_after_the_next() {
    let mut app = App::new(Rows {
        asks: true,
        ..Rows::default()
    });
    app.press(asks_at(&app, "B"), mouse::Button::Left);
    app.key(keyboard::key::Named::Tab, keyboard::Modifiers::default());
    assert!(app.is_closed());
    app.point(asks_at(&app, "A"));
    app.send(&CLICK);
    assert_eq!(source_of(&app), Some(Id::new("row-A")));
    app.rows.without_a = true;
    app.frame();
    assert!(app.is_closed());
    assert_ne!(app.focused(), Some(Id::new("dots-B")));
}

/// A right press that opens another menu in place of the open one is no reason
/// to forget what had the focus before the first: a row cannot have it, so
/// that control has it again once the second closes.
#[test]
fn the_focus_goes_back_over_a_menu_that_another_replaced() {
    for held in [Held::Column, Held::PopUp] {
        let mut app = App::new(Rows {
            held,
            ..Rows::default()
        });
        app.focus(Id::new("button-A"));
        let (a, b) = (row_bounds(&app, "A"), row_bounds(&app, "B"));
        app.press(Point::new(a.x + 200.0, a.y + 5.0), mouse::Button::Right);
        assert_ne!(app.focused(), Some(Id::new("button-A")), "{held:?}");
        app.press(Point::new(b.x + 60.0, b.y + 5.0), mouse::Button::Right);
        assert_eq!(source_of(&app), Some(Id::new("row-B")), "{held:?}");
        app.key(keyboard::key::Named::Escape, keyboard::Modifiers::default());
        assert!(app.is_closed(), "{held:?}");
        assert_eq!(app.focused(), Some(Id::new("button-A")), "{held:?}");
    }
}

/// A button's menu hangs from it with their visible edges on one line and no
/// gap: below it and from its start, or where the window has no room for that,
/// above it, or from its end. Where the button is nearer the window's edge than
/// the shadow of the card reaches, the card is as near to that edge as its
/// shadow lets it be, and the menu still opens.
#[test]
fn a_menu_meets_its_source_at_its_visible_edge() {
    use crate::window::fixture::Mounted;
    const ROOM: Size = Size::new(600.0, 400.0);
    let (wide, high) = (40.0, 20.0);
    let shadow = crate::popup_surface::shadow_padding();
    // Where the button is across, and the card's left edge or its right one
    let (left, right) = (shadow.left, ROOM.width - shadow.right);
    let far = ROOM.width - wide;
    let across = [
        (0.0, Some(left), None),
        (left, Some(left), None),
        (200.0, Some(200.0), None),
        (far - shadow.right, None, Some(right)),
        (far, None, Some(right)),
    ];
    for (x, starts, ends) in across {
        for (y, below) in [(0.0, true), (100.0, true), (ROOM.height - high, false)] {
            let view = move || {
                let menu = Menu::new().item(MenuItem::new("Copy", ()));
                let button = native::button(native::space().width(wide).height(high))
                    .padding(0)
                    .on_press(Toggle);
                let button = crate::window::menu_button("button", menu, button);
                let across = native::row(vec![native::space().width(x).into(), button]);
                native::column(vec![native::space().height(y).into(), across.into()]).into()
            };
            let mut window = Mounted::new(ROOM);
            let middle = Point::new(x + wide / 2.0, y + high / 2.0);
            window.press(&view, middle, mouse::Button::Left);
            let card = window.menu_card().unwrap_or_else(|| panic!("at {x}, {y}"));
            if let Some(starts) = starts {
                assert_eq!(card.x, starts, "{x}, {y}");
            }
            if let Some(ends) = ends {
                assert_eq!(card.x + card.width, ends, "{x}, {y}");
            }
            if below {
                assert_eq!(card.y, y + high, "{x}, {y}");
            } else {
                assert_eq!(card.y + card.height, y, "{x}, {y}");
            }
        }
    }
}

/// A window that is one source of a menu
fn everywhere() -> Element<'static, &'static str> {
    let menu = ["Copy", "Rename"].map(|label| MenuItem::new(label, label));
    let menu = menu.into_iter().fold(Menu::new(), Menu::item);
    let space = native::space().width(Length::Fill).height(Length::Fill);
    crate::window::context_menu("everywhere", menu, space)
}

/// A right press opens the menu wherever in the window it is, with the whole
/// card and its shadow in view. Its corner is at the pointer, or as near as
/// the shadow lets it be where the pointer is nearer the window's edge.
#[test]
fn a_right_press_opens_a_menu_up_to_the_windows_edges() {
    use crate::window::fixture::Mounted;
    const ROOM: Size = Size::new(400.0, 300.0);
    let view = &everywhere;
    let shadow = crate::popup_surface::shadow_padding();
    let (right, bottom) = (ROOM.width - 1.0, ROOM.height - 1.0);
    // The first and last pixels, and those round the shadow's reach
    let across = [0.0, 4.0, 7.0, 8.0, 9.0, 150.0];
    let down = [0.0, 4.0, 5.0, 6.0, 120.0];
    let from_right = [0.0, 7.0, 8.0, 9.0].map(|x| right - x);
    let from_bottom = [0.0, 9.0, 10.0, 11.0].map(|y| bottom - y);
    for x in across.into_iter().chain(from_right) {
        for y in down.into_iter().chain(from_bottom) {
            let mut window = Mounted::new(ROOM);
            window.press(view, Point::new(x, y), mouse::Button::Right);
            let card = window.menu_card().unwrap_or_else(|| panic!("at {x}, {y}"));
            // The pointer is a pixel, brought inside what the shadow leaves
            let x = x.clamp(shadow.left, right - shadow.right);
            let y = y.clamp(shadow.top, bottom - shadow.bottom);
            let near = |edge: f32, start: f32| edge == start || edge == start + 1.0;
            assert!(
                near(card.x, x) || near(card.x + card.width, x),
                "{x}: {card:?}"
            );
            assert!(
                near(card.y, y) || near(card.y + card.height, y),
                "{y}: {card:?}"
            );
            assert!(card.x >= shadow.left && card.y >= shadow.top, "{card:?}");
            assert!(card.x + card.width + shadow.right <= ROOM.width, "{card:?}");
            assert!(
                card.y + card.height + shadow.bottom <= ROOM.height,
                "{card:?}"
            );
        }
    }
}

/// In a window so narrow that neither side of the pointer has room for the
/// card's narrowest form, the card opens across the pointer
#[test]
fn a_right_press_in_a_narrow_window_opens_a_menu_across_the_pointer() {
    use crate::window::fixture::Mounted;
    let mut window = Mounted::new(Size::new(140.0, 300.0));
    window.press(&everywhere, Point::new(70.0, 100.0), mouse::Button::Right);
    let card = window.menu_card().expect("the menu opens");
    let shadow = crate::popup_surface::shadow_padding();
    assert!(card.x < 70.0 && card.x + card.width > 71.0, "{card:?}");
    assert!(card.x >= shadow.left && card.x + card.width + shadow.right <= 140.0);
}

/// There is one builder of a menu's cards: a menu that the app provides has
/// the cards, the rows, the marks and the messages of the same menu
/// declared, with a submenu open and the rest of its rows shown
#[test]
fn a_declared_menu_and_a_provided_one_are_the_same_cards() {
    use crate::menu_surface::{more_key, row_key};
    let opened = |provided: bool| {
        let mut app = App::new(Rows {
            provided,
            full: true,
            ..Rows::default()
        });
        app.press(row_bounds(&app, "A").center(), mouse::Button::Right);
        assert_eq!(app.declared().is_some(), !provided);
        assert_eq!(app.window.chain().is_some(), provided);
        let mut shown = vec![(app.surfaces(), app.texts())];
        let rest = app.menu_row_of(&[], more_key(None, "Show more", 0));
        app.press(rest.expect("the rest").center(), mouse::Button::Left);
        shown.push((app.surfaces(), app.texts()));
        let folder = row_key("Move", true, 0);
        let row = app.menu_row_of(&[], folder).expect("the submenu's row");
        app.press(row.center(), mouse::Button::Left);
        shown.push((app.surfaces(), app.texts()));
        let down = app.menu_row_of(&[folder], row_key("Down", false, 0));
        app.press(down.expect("the submenu").center(), mouse::Button::Left);
        assert!(app.is_closed());
        (shown, app.app)
    };
    let (declared, provided) = (opened(false), opened(true));
    assert_eq!(declared, provided);
    let (shown, sent) = declared;
    assert_eq!(sent, [Message::Chose("Down A".into())]);
    let says = |at: usize, label: &str| shown[at].1.iter().any(|(text, _)| text == label);
    assert!(says(0, "Pinned") && !says(0, "Archive") && !says(0, "Down"));
    assert!(says(1, "Archive") && !says(1, "Down"), "the rest is shown");
    assert!(says(2, "Archive") && says(2, "Down"), "and the submenu");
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
    assert_eq!(declared.entry(), Entry::Keyboard);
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

/// The message of a menu, an app's value: its end comes back to the window
struct ComesBack(Context, Rc<Cell<usize>>);

impl Drop for ComesBack {
    fn drop(&mut self) {
        drop(self.0.menus.borrow_mut());
        self.1.set(self.1.get() + 1);
    }
}

/// What a source declares holds an app's values, and is dropped with nothing
/// borrowed: when the same widget is laid out again in the view, and when the
/// next view begins
#[test]
fn a_declaration_that_is_replaced_is_dropped_with_nothing_borrowed() {
    let context = Context::default();
    let ended = Rc::new(Cell::new(0));
    let widget = Rc::default();
    let declare = || {
        let message = ComesBack(context.clone(), ended.clone());
        let menu = Menu::new().item(MenuItem::new("Copy", message));
        context.declare(&Id::new("row"), &widget, &Rc::new(menu));
    };
    context.view_begins::<ComesBack>();
    declare();
    declare();
    assert_eq!(ended.get(), 1, "laid out again");
    context.view_begins::<ComesBack>();
    assert_eq!(ended.get(), 2, "another view");
}

/// Two widgets that declare a menu under one identity are a mistake while
/// both exist. One laid out again is not two, and neither is one of which the
/// other has taken the place.
#[test]
fn an_identity_is_shared_by_two_widgets_that_both_exist() {
    let context = Context::default();
    let source = Id::new("row");
    let declare = |widget: &Rc<declared::WidgetIdentity>| {
        context.declare(&source, widget, &Rc::new(Menu::<Message>::new()));
    };
    context.view_begins::<Message>();
    let first = Rc::default();
    declare(&first);
    declare(&first);
    assert_eq!(context.menu_mistakes(), [], "laid out again");
    let second = Rc::default();
    declare(&second);
    declare(&first);
    let shared = MenuMistake::SharedIdentity {
        source: source.clone(),
    };
    assert_eq!(context.menu_mistakes(), [shared], "said once");
    drop(first);
    assert_eq!(context.menu_mistakes(), [], "the other is gone");
    context.view_begins::<Message>();
    declare(&second);
    assert_eq!(context.menu_mistakes(), [], "in the next view");
}

/// A menu declared where no window can open it is a mistake that is met as
/// the view is laid out, as any declaration is as it is traversed
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "outside any window root")]
fn a_menu_outside_any_window_root_is_a_construction_error() {
    drop(UserInterface::build(
        everywhere(),
        SIZE,
        user_interface::Cache::new(),
        &mut renderer(),
    ));
}

/// The menu of an identity is the one laid out last, also where an earlier
/// widget is laid out again; and what a widget that is gone declared is
/// dropped with the next declaration
#[test]
fn the_menu_laid_out_last_is_the_one_that_opens() {
    let context = Context::default();
    let source = Id::new("row");
    let declare = |widget: &Rc<declared::WidgetIdentity>, rows: usize| {
        let menu = (0..rows).fold(Menu::new(), |menu, row| {
            menu.item(MenuItem::new(
                format!("{row}"),
                Message::Chose(String::new()),
            ))
        });
        let menu = Rc::new(menu);
        context.declare(&source, widget, &menu);
        Rc::downgrade(&menu)
    };
    let opens = || {
        let menu = context.open_menu::<Message>(&source);
        menu.map(|menu| menu.rows().len())
    };
    context.view_begins::<Message>();
    let (first, second) = (Rc::default(), Rc::default());
    declare(&first, 1);
    let of_second = declare(&second, 2);
    assert_eq!(opens(), Some(2));
    declare(&first, 3);
    assert_eq!(opens(), Some(3));
    drop(second);
    declare(&first, 3);
    assert!(of_second.upgrade().is_none(), "it is gone, and its menu");
}

/// A menu bar's root, an app's value: that it is copied, and that it is
/// dropped, both come back to the window
struct BarRoot(Context, Rc<Cell<usize>>);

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
    let came = Rc::new(Cell::new(0));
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
