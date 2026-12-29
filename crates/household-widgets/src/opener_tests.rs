// SPDX-License-Identifier: GPL-3.0-only
//! The controls that open a menu, each in a window through the native
//! runtime: a split button's menu part, a menu bar's title, a tab strip's
//! overflow button and the button of a menu a part declares. Who has the focus
//! when the menu has closed goes by how it was opened and what closed it, and
//! is the same for all of them.

use super::*;
use crate::button::{Button, ButtonLook};
use crate::layout::Side;
use crate::menu::{Menu, MenuItem};
use crate::menu_bar::MenuBar;
use crate::popup::{FocusProbe, FrozenClock, Panel};
use crate::split_button::SplitButton;
use crate::tab_strip::{Overflow, Tab, TabId, TabStrip, TabStripModel};
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::widget as native;
use cosmic::iced::window as native_window;
use cosmic::iced::{Length, Point};
use std::time::Instant;

/// The controls of the window, which are also the roots of its menus. The last
/// opens a menu that is declared round it
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opener {
    Split,
    File,
    Edit,
    HiddenLeft,
    HiddenRight,
    More,
}

impl Opener {
    /// One of each kind
    const KINDS: [Self; 4] = [Self::Split, Self::File, Self::HiddenRight, Self::More];

    /// The control's own identity
    fn id(self) -> Id {
        match self {
            Self::Split => Id::new("split"),
            Self::Edit => MenuBar::<Self>::title_id("bar", 0),
            Self::File => MenuBar::<Self>::title_id("bar", 1),
            Self::HiddenLeft => TabStrip::<Message, Self>::overflow_id("strip", Overflow::Left),
            Self::HiddenRight => TabStrip::<Message, Self>::overflow_id("strip", Overflow::Right),
            Self::More => Id::new("more"),
        }
    }

    /// What its menu hangs from
    fn source(self) -> Id {
        match self {
            Self::More => Id::new("row"),
            other => other.id(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Chose(&'static str),
    Other,
}

type Ev = UiEvent<Opener, Message>;

/// The menu of every control
fn menu() -> Menu<Message> {
    Menu::new()
        .item(MenuItem::new("Pine", Message::Chose("Pine")))
        .item(MenuItem::new("Elm", Message::Chose("Elm")))
}

const TABS: u64 = 8;

/// What the application shows
struct Shown {
    /// The control that is no longer there
    gone: Option<Opener>,
    /// The button that opens the declared menu cannot be pressed
    disabled: bool,
    tabs: TabStripModel,
}

impl Shown {
    fn new() -> Self {
        Self {
            gone: None,
            disabled: false,
            tabs: TabStripModel::new((0..TABS).map(TabId).collect(), None),
        }
    }

    fn has(&self, opener: Opener) -> bool {
        self.gone != Some(opener)
    }

    /// The last of the tabs comes into view, so that none is hidden on the
    /// right, and the declared menu's button is disabled
    fn disable(&mut self) {
        self.disabled = true;
        self.tabs.choose_hidden(TabId(TABS - 1));
    }
}

fn panels(window: &WindowUi<Opener>) -> Vec<Panel<'_, Ev>> {
    let Some(request) = window.chain() else {
        return Vec::new();
    };
    let source = request.root().source();
    let below = MenuPlace::Beside {
        side: Side::Below,
        width: None,
    };
    request.menu_panels(menu().map(UiEvent::Application), "menu", source, below)
}

fn view<'w>(window: &'w WindowUi<Opener>, shown: &Shown) -> Element<'w, Ev> {
    let open = window.chain().map(|chain| *chain.root());
    let mut lines: Vec<Element<'_, Message>> = Vec::new();
    // A title is known by its place, so the one that goes is the last
    let titles = [("Edit", Opener::Edit), ("File", Opener::File)];
    let titles = titles
        .into_iter()
        .filter(|(_, root)| shown.has(*root))
        .map(|(label, root)| (label.to_string(), root))
        .collect();
    let bar = MenuBar::new("bar", titles).open(open);
    let bar = bar.view(crate::layout::child(|_| native::space().into()));
    lines.push(native::row(vec![bar]).height(40).into());
    lines.push(
        Button::secondary("Before")
            .id(Id::new("before"))
            .on_press(Message::Other)
            .into(),
    );
    if shown.has(Opener::Split) {
        let split = SplitButton::new(
            ButtonLook::Secondary,
            "New",
            "Choose a kind",
            Opener::Split,
            Opener::Split.id(),
        );
        let split = split.open(open == Some(Opener::Split));
        lines.push(split.on_press(Message::Other).into());
    }
    if shown.has(Opener::HiddenRight) {
        let order = shown.tabs.order().iter();
        let tabs = order.map(|id| Tab {
            id: *id,
            title: Rc::new(|_| crate::layout::child(|_| native::text("Harbour").into())),
            icon: None,
            identity: None,
            action: "Show this tab".into(),
            preview: None,
            on_select: Message::Other,
            on_close: None,
        });
        let (left, right) = (Opener::HiddenLeft, Opener::HiddenRight);
        lines.push(TabStrip::new("strip", &shown.tabs, tabs.collect(), left, right).view());
    }
    if shown.has(Opener::More) {
        let more = Button::tertiary("More")
            .id(Opener::More.id())
            .on_press_maybe((!shown.disabled).then_some(Toggle));
        lines.push(menu_button(Opener::More.source(), menu(), more));
    }
    let content: Element<'_, Message> = native::column(lines).spacing(10).into();
    let content = native::container(content).width(Length::Fill);
    window
        .mount(content, panels(window), |message| message)
        .into()
}

const SIZE: Size = Size::new(500.0, 500.0);

/// Where nothing is
const OUTSIDE: Point = Point::new(490.0, 480.0);

struct App {
    /// The delay before information shows passes only as the test says
    _clock: FrozenClock,
    window: WindowUi<Opener>,
    shown: Shown,
    /// A row that is chosen disables the control its menu hangs from
    disables: bool,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    chosen: Vec<Message>,
}

fn redraw() -> Event {
    Event::Window(native_window::Event::RedrawRequested(Instant::now()))
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            _clock: FrozenClock::new(),
            window: WindowUi::new(fixture::icon),
            shown: Shown::new(),
            disables: false,
            renderer: crate::test_renderer::renderer(),
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            chosen: Vec::new(),
        };
        app.frame();
        app
    }

    fn with<T>(
        &mut self,
        with: impl FnOnce(
            &mut UserInterface<'_, Ev, Theme, Renderer>,
            &mut Renderer,
            mouse::Cursor,
            &mut Vec<Ev>,
        ) -> T,
    ) -> T {
        let mut published = Vec::new();
        let root = view(&self.window, &self.shown);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, SIZE, cache, &mut self.renderer);
        let result = with(&mut ui, &mut self.renderer, self.cursor, &mut published);
        self.cache = Some(ui.into_cache());
        for event in published {
            match event {
                UiEvent::Internal(action) => self.window.apply(action),
                UiEvent::Application(message) => {
                    if self.disables && matches!(message, Message::Chose(_)) {
                        self.shown.disable();
                    }
                    self.chosen.push(message);
                }
            }
        }
        result
    }

    /// `event`, in a view of its own
    fn send(&mut self, event: Event) {
        self.with(|ui, renderer, cursor, published| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let _ = ui.update(&[event], cursor, renderer, clipboard, published);
        });
    }

    fn frame(&mut self) {
        self.send(redraw());
        self.send(redraw());
    }

    fn point(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: at }));
        self.frame();
    }

    fn press(&mut self, at: Point) {
        self.point(at);
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            self.send(Event::Mouse(event));
        }
        self.frame();
    }

    fn key(&mut self, key: Named) {
        let none = keyboard::Modifiers::default();
        self.send(crate::switch_tests::key(
            keyboard::Key::Named(key),
            none,
            false,
        ));
        self.frame();
    }

    fn focus(&mut self, id: Id) {
        self.with(|ui, renderer, _, _| {
            ui.operate(renderer, &mut operation::focusable::focus::<()>(id));
        });
        self.frame();
    }

    fn stops(&mut self) -> FocusProbe {
        let mut probe = FocusProbe::default();
        self.with(|ui, renderer, _, _| ui.operate(renderer, &mut probe));
        probe
    }

    fn drawn(&mut self) -> Vec<u8> {
        self.with(|ui, renderer, cursor, _| {
            let theme = Theme::light();
            let colour = theme.cosmic().on_bg_color().into();
            let style = renderer::Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            };
            ui.draw(renderer, &theme, &style, cursor);
            let size = Size::new(SIZE.width as u32, SIZE.height as u32);
            renderer.screenshot(size, 1.0, theme.cosmic().bg_color().into())
        })
    }

    /// What the control has been told of its menu
    #[cfg(feature = "a11y")]
    fn told(&mut self, opener: Opener) -> Option<bool> {
        struct Open(Id, Option<bool>);
        impl Operation for Open {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn custom(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn std::any::Any) {
                if id == Some(&self.0)
                    && let Some(menu) = state.downcast_ref::<crate::pressable::MenuOpen>()
                {
                    self.1 = menu.0;
                }
            }
        }
        let mut open = Open(opener.id(), None);
        self.with(|ui, renderer, _, _| ui.operate(renderer, &mut open));
        open.1
    }

    fn place(&self, opener: Opener) -> Point {
        let bounds = self.window.anchors().visible(&opener.source());
        bounds
            .unwrap_or_else(|| panic!("{opener:?} is shown"))
            .center()
    }

    fn row(&self, label: &str) -> Point {
        let namespace = match self.window.declared() {
            Some(declared) => format!("declared-{:?}", declared.source()),
            None => "menu".to_string(),
        };
        let key = crate::menu_surface::row_key(label, false, 0);
        let row = crate::menu_surface::row_id(&namespace, &[], key);
        let bounds = self.window.anchors().visible(&row);
        bounds
            .unwrap_or_else(|| panic!("{label} is shown"))
            .center()
    }

    /// What opened the menu that is open
    fn open(&self) -> Option<Opener> {
        let own = self.window.chain().map(|chain| *chain.root());
        own.or(self.window.declared().map(|_| Opener::More))
    }

    /// Opens the menu of `opener`
    fn opens(&mut self, opener: Opener, entry: Entry) {
        match entry {
            Entry::Keyboard => {
                self.focus(opener.id());
                self.key(Named::Enter);
            }
            Entry::Pointer => {
                self.focus(Id::new("before"));
                self.press(self.place(opener));
            }
        }
        assert_eq!(self.open(), Some(opener), "{entry:?}");
    }

    /// The menu is closed and `expected` has the focus, which is seen: the
    /// window without it is another picture
    fn is_left_with(&mut self, expected: Option<Id>, how: &str) {
        assert_eq!(self.open(), None, "{how}");
        assert_eq!(self.stops().focused, expected, "{how}");
        if expected.is_some() {
            self.point(OUTSIDE);
            let with = self.drawn();
            self.focus(Id::new("nothing"));
            assert_eq!(self.stops().focused, None);
            assert!(with != self.drawn(), "{how}: the focus is not seen");
        }
    }
}

/// How a menu closes
#[derive(Clone, Copy, Debug, PartialEq)]
enum Close {
    Escape,
    RowByKey,
    RowPressed,
    PressOutside,
    Tab,
    Application,
    SourceGone,
}

/// A menu closed by a key leaves the focus with the control that opened it, so
/// that the keyboard goes on from there. One closed in any other way gives it
/// back to what had it as the menu opened: the same control where a key opened
/// it, and nothing where the pointer did, since a press drops the focus.
#[test]
fn who_has_the_focus_when_a_menu_has_closed_goes_by_what_closed_it() {
    use Close::{Application, Escape, PressOutside, RowByKey, RowPressed, SourceGone, Tab};
    for opener in Opener::KINDS {
        for entry in [Entry::Keyboard, Entry::Pointer] {
            for close in [
                Escape,
                RowByKey,
                RowPressed,
                PressOutside,
                Tab,
                Application,
                SourceGone,
            ] {
                let mut app = App::new();
                app.opens(opener, entry);
                match close {
                    Escape => app.key(Named::Escape),
                    RowByKey => {
                        app.key(Named::ArrowDown);
                        app.key(Named::Enter);
                    }
                    RowPressed => app.press(app.row("Elm")),
                    PressOutside => app.press(OUTSIDE),
                    Tab => app.key(Named::Tab),
                    Application => {
                        app.window.close();
                        app.frame();
                    }
                    SourceGone => {
                        app.shown.gone = Some(opener);
                        app.frame();
                    }
                }
                let by_key = matches!(close, Escape | RowByKey | Tab);
                let expected = (by_key || entry == Entry::Keyboard).then(|| opener.id());
                let expected = expected.filter(|_| close != SourceGone);
                app.is_left_with(expected, &format!("{opener:?} {entry:?} {close:?}"));
                let chosen = matches!(close, RowByKey | RowPressed);
                assert_eq!(app.chosen.len(), usize::from(chosen), "{close:?}");
            }
        }
    }
}

/// Which act closed a menu is asked of the last one alone, and only in the view
/// after it. A key pressed in the menu is no reason for the control to have the
/// focus when the application closes the menu later, whether the menu kept the
/// key (an arrow) or the application had it (F5); and nor is an arrow once the
/// pointer has pressed a row.
#[test]
fn a_menu_the_application_closes_was_not_closed_by_the_key_before() {
    for opener in Opener::KINDS {
        let mut app = App::new();
        for key in [Named::ArrowDown, Named::F5] {
            app.opens(opener, Entry::Pointer);
            app.key(key);
            app.window.close();
            app.frame();
            app.is_left_with(None, &format!("{opener:?} {key:?}"));
        }
        app.opens(opener, Entry::Pointer);
        app.key(Named::ArrowDown);
        app.press(app.row("Pine"));
        app.is_left_with(None, &format!("{opener:?}"));
    }
}

/// A control that is disabled by a row of its own menu has the focus as the
/// menu closes, though a disabled control is no stop: the keyboard's place is
/// not lost for what the menu did.
#[test]
fn a_control_that_its_own_menu_disables_has_the_focus_once_the_menu_closes() {
    for opener in [Opener::HiddenRight, Opener::More] {
        for entry in [Entry::Keyboard, Entry::Pointer] {
            for by_key in [true, false] {
                let mut app = App::new();
                app.disables = true;
                app.opens(opener, entry);
                if by_key {
                    app.key(Named::ArrowDown);
                    app.key(Named::Enter);
                } else {
                    app.press(app.row("Pine"));
                }
                let expected = by_key || entry == Entry::Keyboard;
                let how = format!("{opener:?} {entry:?} {by_key}");
                app.is_left_with(expected.then(|| opener.id()), &how);
                let stops = app.stops().ids;
                assert!(!stops.contains(&opener.id()), "{how}: it is disabled");
            }
        }
    }
}

/// A press on one control while the menu of another is open opens its own in
/// that one's place. A key that closes it leaves the focus with the second, and
/// a press outside gives it back to what had it as the first opened.
#[test]
fn a_menu_opened_in_place_of_another_closes_to_its_own_control() {
    for first in Opener::KINDS {
        for second in Opener::KINDS {
            if first == second {
                continue;
            }
            for entry in [Entry::Keyboard, Entry::Pointer] {
                let how = format!("{first:?} {entry:?}, then {second:?}");
                for by_key in [true, false] {
                    let mut app = App::new();
                    // The lower control's menu does not lie over the others
                    app.opens(first, entry);
                    let at = app.place(second);
                    if app.window.anchors().surfaces()[0].contains(at) {
                        continue;
                    }
                    app.press(at);
                    assert_eq!(app.open(), Some(second), "{how}");
                    if by_key {
                        app.key(Named::Escape);
                        app.is_left_with(Some(second.id()), &how);
                    } else {
                        app.press(OUTSIDE);
                        let expected = (entry == Entry::Keyboard).then(|| first.id());
                        app.is_left_with(expected, &how);
                    }
                }
            }
        }
    }
}

/// An assistive click opens the menu as a key does, on its first row, and the
/// control knows whether its menu is open, which its node says.
#[cfg(feature = "a11y")]
#[test]
fn an_assistive_click_opens_a_menu_on_its_first_row() {
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, TreeId};
    for opener in Opener::KINDS {
        let mut app = App::new();
        assert_eq!(app.told(opener), Some(false), "{opener:?}");
        app.send(Event::A11y(
            opener.id(),
            ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(0),
                data: None,
            },
        ));
        app.frame();
        assert_eq!(app.open(), Some(opener));
        for other in Opener::KINDS {
            assert_eq!(app.told(other), Some(other == opener), "{opener:?}");
        }
        app.key(Named::Enter);
        assert_eq!(app.chosen, [Message::Chose("Pine")], "{opener:?}");
        assert_eq!(app.told(opener), Some(false), "{opener:?}");
    }
}
