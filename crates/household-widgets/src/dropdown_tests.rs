// SPDX-License-Identifier: GPL-3.0-only
//! A dropdown under a window root, through the native runtime: its list is
//! the window's one chain, replaces another open menu, sets the value once
//! when an option is chosen, works from the keyboard, and a disabled option
//! explains itself. The same list can reveal additional choices in place.

use super::*;
use crate::focus::FocusProbe;
use crate::menu::Row;
use crate::menu_surface::{more_key, row_id, row_key};
use crate::popup::{FrozenClock, Panel};
use crate::test_renderer::renderer;
use crate::view::choice::numbered;
use crate::window::{Entry, MenuPlace, UiEvent, WindowAction, WindowUi};
use cosmic::Renderer;
use cosmic::iced::advanced::widget::{Id, Operation, operation};
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::widget as native;
use cosmic::iced::window as native_window;
use cosmic::iced::{Event, Point, Rectangle, Size, event, keyboard, mouse};
use std::time::Instant;

/// The width a trigger needs to show any of `labels` whole.
fn trigger_width(labels: &[&str]) -> f32 {
    choice_width(labels.iter().map(|label| (*label, 0.0)))
}

/// What is said of a trigger that shows `value` and has nothing beside it.
fn shows(value: &str) -> Said {
    Said {
        standing: Standing::Shows(value.to_owned()),
        ..Said::default()
    }
}

/// The menu of another area, which the app provides
#[derive(Clone, Debug, PartialEq)]
struct Other;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Size(usize),
    Elsewhere,
}

type Ev = UiEvent<Other, Message>;

fn icon(name: &'static str) -> cosmic::widget::icon::Handle {
    cosmic::widget::icon::from_name(name).handle()
}

fn panels<'a>(window: &'a WindowUi<Other>) -> Vec<Panel<'a, Ev>> {
    let Some(request) = window.chain() else {
        return Vec::new();
    };
    request.menu_panels(
        crate::menu::Menu::new().item(crate::menu::MenuItem::new(
            "Elsewhere",
            UiEvent::Application(Message::Elsewhere),
        )),
        "other",
        Id::new("other"),
        MenuPlace::Beside {
            side: crate::layout::Side::Below,
            width: None,
        },
    )
}

#[derive(Default)]
struct Picker {
    icons: bool,
    reveal: Option<usize>,
    locked: bool,
    width: Option<f32>,
    /// The options are [`LONG`], the last of them a long one, and none is
    /// disabled
    long: bool,
    /// The options are these, none disabled
    labels: Option<&'static [&'static str]>,
    /// The first option alone has an icon
    first_icon: bool,
    /// The dropdown fills its row
    fills: bool,
    /// The dropdown is in a scroller this wide, which shows part of it
    scroller: Option<f32>,
    /// All of it is in a modal pop-up of the toolkit's, as an application's
    /// dialog is, on a red ground
    dialog: bool,
}

impl Picker {
    /// The room between the other trigger and the dropdown: enough that the
    /// other's menu does not reach over, and little enough that the
    /// dropdown of long options has all the width it wants in the window
    fn gap(&self) -> f32 {
        if self.long || self.labels.is_some() {
            20.0
        } else {
            300.0
        }
    }
}

const LONG: [&str; 3] = [
    "Never",
    "After five minutes",
    "Only when the window is in front",
];

fn view<'w>(window: &'w WindowUi<Other>, selected: usize, picker: &Picker) -> Element<'w, Ev> {
    let menu = crate::window::fixture::opener("other", 60.0, 30.0);
    let menu = crate::window::trigger("other", Other, menu);
    let sizes = if let Some(labels) = picker.labels {
        labels.to_vec()
    } else if picker.long {
        LONG.to_vec()
    } else {
        vec!["Small", "Medium", "Large"]
    };
    let choices = numbered(sizes).enumerate().map(|(at, choice)| {
        let is_disabled = at == 2 && picker.labels.is_none() && !picker.long;
        let choice = choice.disabled(is_disabled.then_some("Not available on this screen"));
        if picker.icons || (picker.first_icon && at == 0) {
            choice.icon(icon("view-list-symbolic"))
        } else {
            choice
        }
    });
    let mut sizes = Dropdown::new(choices, &selected, Message::Size)
        .disabled(picker.locked.then_some("The screen is locked"));
    if let Some(visible) = picker.reveal {
        sizes = sizes.reveal_after(visible, "More sizes");
    }
    let mut sizes = match picker.width {
        _ if picker.fills => sizes.element_of_width("sizes", Length::Fill),
        Some(width) => sizes.element_of_width("sizes", width),
        None => sizes.element("sizes"),
    };
    if let Some(width) = picker.scroller {
        sizes = native::scrollable(sizes).horizontal().width(width).into();
    }
    let content: Element<'w, Message> = native::column(vec![
        native::row(vec![
            menu,
            native::space().width(picker.gap()).into(),
            sizes,
            native::space().width(20).into(),
        ])
        .align_y(cosmic::iced::Alignment::Center)
        .into(),
        native::space().height(300).into(),
    ])
    .into();
    let content = if picker.dialog {
        let red = cosmic::iced::Color::from_rgb(1.0, 0.0, 0.0);
        let ground = move |_: &Theme| cosmic::iced::widget::container::background(red);
        let ground = cosmic::theme::Container::custom(ground);
        cosmic::widget::popover(native::space().width(Length::Fill).height(Length::Fill))
            .modal(true)
            .popup(native::container(content).class(ground))
            .into()
    } else {
        content
    };
    window
        .mount(content, panels(window), |message| message)
        .into()
}

struct App {
    /// The delay before information shows passes only as the test says
    _clock: FrozenClock,
    window: WindowUi<Other>,
    selected: usize,
    picker: Picker,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    app: Vec<Message>,
    /// The window's size
    size: Size,
    /// Whether anything took the last event sent
    sent: event::Status,
}

const SIZE: Size = Size::new(500.0, 500.0);

impl App {
    fn new() -> Self {
        let renderer = renderer();
        let window = WindowUi::new(crate::window::fixture::icon);
        window.set_focused_for_tests(true);
        let mut app = Self {
            _clock: FrozenClock::new(),
            window,
            selected: 0,
            picker: Picker::default(),
            renderer,
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            app: Vec::new(),
            size: SIZE,
            sent: event::Status::Ignored,
        };
        app.frame();
        app
    }

    fn send(&mut self, events: &[Event]) {
        let mut published = Vec::new();
        {
            let root = view(&self.window, self.selected, &self.picker);
            let cache = self.cache.take().unwrap_or_default();
            let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
            for event in events {
                let (_, statuses) = ui.update(
                    std::slice::from_ref(event),
                    self.cursor,
                    &mut self.renderer,
                    &mut cosmic::iced::advanced::clipboard::Null,
                    &mut published,
                );
                self.sent = statuses[0];
            }
            self.cache = Some(ui.into_cache());
        }
        for event in published {
            match event {
                UiEvent::Internal(action) => {
                    let action: WindowAction<Other> = action;
                    self.window.apply(action);
                }
                UiEvent::Application(message) => {
                    // The app sets the value from the message, once per message
                    if let Message::Size(i) = message {
                        self.selected = i;
                    }
                    self.app.push(message);
                }
            }
        }
    }

    fn frame_at(&mut self, now: Instant) {
        for _ in 0..2 {
            self.send(&[Event::Window(native_window::Event::RedrawRequested(now))]);
        }
    }

    fn frame(&mut self) {
        self.frame_at(Instant::now());
    }

    fn visible(&self, id: &Id) -> Option<Rectangle> {
        self.window.anchors().visible(id)
    }

    fn click(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(&[Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        self.frame();
        self.send(&[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        self.send(&[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
        self.frame();
    }

    fn key(&mut self, key: keyboard::Key, modifiers: keyboard::Modifiers) {
        self.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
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

    fn named(&mut self, key: keyboard::key::Named) {
        self.key(keyboard::Key::Named(key), keyboard::Modifiers::empty());
    }

    /// Send one key press, and say whether anything in the window took it
    fn press_key(&mut self, key: keyboard::key::Named) -> event::Status {
        self.sent = event::Status::Ignored;
        self.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: keyboard::Key::Named(key),
            key: keyboard::Key::Named(key),
            modifiers: keyboard::Modifiers::empty(),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
        })]);
        self.sent
    }

    /// The colour drawn at `at`
    fn drawn_at(&mut self, at: Point) -> [u8; 4] {
        self.drawn_under(mouse::Cursor::Unavailable, at)
    }

    /// The colour drawn at `at` while the pointer is where `cursor` has it
    fn drawn_under(&mut self, cursor: mouse::Cursor, at: Point) -> [u8; 4] {
        use cosmic::iced::advanced::renderer::Headless as _;
        let root = view(&self.window, self.selected, &self.picker);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
        let _ = ui.update(
            &[Event::Window(native_window::Event::RedrawRequested(
                Instant::now(),
            ))],
            cursor,
            &mut self.renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Vec::new(),
        );
        let style = renderer::Style {
            icon_color: cosmic::iced::Color::BLACK,
            text_color: cosmic::iced::Color::BLACK,
            scale_factor: 1.0,
        };
        let theme = Theme::light();
        ui.draw(&mut self.renderer, &theme, &style, cursor);
        self.cache = Some(ui.into_cache());
        let size = Size::new(self.size.width as u32, self.size.height as u32);
        let ground = cosmic::iced::Color::WHITE;
        let pixels = self.renderer.screenshot(size, 1.0, ground);
        let place = at.y as usize * size.width as usize + at.x as usize;
        pixels.as_chunks::<4>().0[place]
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let root = view(&self.window, self.selected, &self.picker);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
        ui.operate(&self.renderer, operation);
        self.cache = Some(ui.into_cache());
    }

    fn focused(&mut self) -> Option<Id> {
        let mut probe = FocusProbe::default();
        self.operate(&mut probe);
        probe.focused
    }

    fn focus(&mut self, id: Id) {
        self.operate(&mut operation::focusable::focus::<()>(id));
        self.frame();
    }

    fn is_other_open(&self) -> bool {
        self.window.chain().is_some()
    }

    /// The identity of the open list's row labelled `label`
    fn option_id(&self, label: &str) -> Id {
        self.row(row_key(label, false, 0))
    }

    fn row(&self, key: usize) -> Id {
        let declared = self.window.declared().expect("the list is open");
        row_id(&format!("declared-{:?}", declared.source()), &[], key)
    }

    /// The list the open dropdown declares now
    fn declared_list(&self) -> crate::menu::Menu<Message> {
        self.window
            .declared_menu_for_tests()
            .expect("the list is open")
    }

    fn option(&self, label: &str) -> Rectangle {
        self.visible_option(label)
            .unwrap_or_else(|| panic!("{label} is listed"))
    }

    /// The row that reveals the rest, "More sizes"
    fn more(&self) -> Rectangle {
        self.visible_more().expect("the row that reveals the rest")
    }

    fn visible_more(&self) -> Option<Rectangle> {
        self.visible(&self.row(more_key(None, "More sizes", 0)))
    }

    fn visible_option(&self, label: &str) -> Option<Rectangle> {
        self.visible(&self.option_id(label))
    }

    /// The dropdown's trigger, in the row after the other trigger and a gap
    /// the other's menu does not reach over
    fn trigger(&self) -> Point {
        let first = self.visible(&Id::new("other")).expect("the other trigger");
        Point::new(
            first.x + 60.0 + self.picker.gap() + 20.0,
            first.y + first.height / 2.0,
        )
    }

    /// The width of the open list: its card, without the shadow round it
    fn list_width(&self) -> f32 {
        let shadow = crate::popup_surface::shadow_padding();
        let surfaces = self.window.anchors().surfaces();
        let [list] = surfaces.as_slice() else {
            panic!("the list alone is open: {surfaces:?}");
        };
        list.width - shadow.left - shadow.right
    }

    fn is_dropdown_open(&self) -> bool {
        self.window.declared().is_some()
    }
}

#[test]
fn the_trigger_is_as_wide_as_the_widest_option_and_the_list_as_wide_as_the_trigger() {
    let narrow = trigger_width(&["On", "Off"]);
    let wide = trigger_width(&["On", "Off", "Only when the window is in front"]);
    assert!(wide > narrow + 80.0, "{narrow} {wide}");
    let mut app = App::new();
    // A control high: the Interface line and 12, which is 32 at 14
    let face = app.visible(&Id::new("sizes")).expect("the trigger");
    assert!((face.height - 32.0).abs() < 0.5, "{face:?}");
    app.click(app.trigger());
    assert!(app.is_dropdown_open());
    let list = app.window.anchors().surfaces();
    let width = trigger_width(&["Small", "Medium", "Large"]);
    assert!(
        app.list_width() >= width,
        "the list is at least as wide as its trigger: {list:?} {width}"
    );
}

#[test]
fn a_dropdown_opened_while_a_top_menu_is_open_replaces_it() {
    let mut app = App::new();
    app.click(app.visible(&Id::new("other")).unwrap().center());
    assert!(app.is_other_open());
    app.click(app.trigger());
    assert!(app.is_dropdown_open());
    assert!(!app.is_other_open());
    assert_eq!(
        app.window.anchors().surfaces().len(),
        1,
        "one chain in the window"
    );
    // And the other way: the top menu replaces the list
    app.click(app.visible(&Id::new("other")).unwrap().center());
    assert!(app.is_other_open());
    assert_eq!(app.window.anchors().surfaces().len(), 1);
}

#[test]
fn choosing_an_option_sets_the_value_once_and_closes_the_list() {
    let mut app = App::new();
    app.click(app.trigger());
    app.click(app.option("Medium").center());
    assert_eq!(app.app, [Message::Size(1)]);
    assert_eq!(app.selected, 1);
    assert!(!app.is_dropdown_open());
    // Open again: the chosen option is the selected row, whole and marked
    app.click(app.trigger());
    let outline = app.declared_list().outline();
    assert_eq!(outline[1], "[x] Medium");
    assert!(outline[0].starts_with("[ ] Small"), "{outline:?}");
    app.frame();
    assert_eq!(app.app, [Message::Size(1)], "opening chooses nothing");
}

/// libcosmic shows an application's dialog in a modal pop-up over the view, in
/// the window's root. A dropdown in it opens over it, and choosing an option
/// says so once and leaves the dialog as it was.
#[test]
fn a_dropdown_in_a_dialog_opens_over_it_and_chooses_once() {
    let mut app = App::new();
    app.picker.dialog = true;
    app.frame();
    app.click(app.trigger());
    assert!(app.is_dropdown_open());
    let option = app.option("Medium");
    let red = [255, 0, 0, 255];
    let corner = Point::new(option.x + 2.0, option.center_y());
    assert_ne!(app.drawn_at(corner), red, "the list is over the dialog");
    app.click(option.center());
    assert_eq!(app.app, [Message::Size(1)]);
    assert!(!app.is_dropdown_open());
    assert_eq!(app.drawn_at(corner), red, "the dialog is there still");
    app.click(app.trigger());
    assert_eq!(app.declared_list().outline()[1], "[x] Medium");
    assert_eq!(app.app, [Message::Size(1)], "opening chooses nothing");
}

/// Escape closes the list and goes no further, so that the application does
/// not close its dialog; the focus is on the trigger again, and the next
/// Escape is the application's. A press on the dialog beside the list closes
/// the list too.
#[test]
fn escape_closes_a_dropdown_and_not_the_dialog_it_is_in() {
    use keyboard::key::Named;
    let mut app = App::new();
    app.picker.dialog = true;
    app.frame();
    app.focus(trigger_id("sizes"));
    app.named(Named::Enter);
    assert!(app.is_dropdown_open());
    assert_eq!(app.focused(), Some(app.option_id("Small")));
    assert_eq!(app.press_key(Named::Escape), event::Status::Captured);
    app.frame();
    assert!(!app.is_dropdown_open());
    assert_eq!(app.focused(), Some(trigger_id("sizes")));
    assert_eq!(app.press_key(Named::Escape), event::Status::Ignored);
    // Opened by the pointer in place of another control's menu, and closed by
    // it: nothing has the focus, that control as little as the trigger
    app.click(app.visible(&Id::new("other")).unwrap().center());
    assert!(app.is_other_open());
    app.click(app.trigger());
    assert!(app.is_dropdown_open());
    app.click(Point::new(20.0, 300.0));
    assert!(!app.is_dropdown_open());
    assert_eq!(app.focused(), None);
    // Tab leaves the list from its trigger, and is the application's
    app.focus(trigger_id("sizes"));
    app.named(Named::Enter);
    assert!(app.is_dropdown_open());
    assert_eq!(app.press_key(Named::Tab), event::Status::Ignored);
    assert_eq!(app.focused(), Some(trigger_id("sizes")));
    assert!(app.app.is_empty());
}

/// The list hangs from the trigger with their edges on one line and no gap:
/// their left edges, or their right edges where the window has no room for
/// the list and its shadow (8 px) from the left one
#[test]
fn the_list_is_on_one_line_with_its_trigger() {
    let mut app = App::new();
    app.picker.width = Some(40.0);
    app.frame();
    app.click(app.trigger());
    let shadow = crate::popup_surface::shadow_padding();
    let trigger = app.visible(&Id::new("sizes")).unwrap();
    let wide = app.list_width();
    assert!(wide > trigger.width);
    let room = trigger.x + wide + shadow.right;
    for (width, at_its_start) in [(500.0, true), (room, true), (room - 1.0, false)] {
        app.size.width = width;
        app.frame();
        let list = app.window.anchors().surfaces()[0];
        let bottom = trigger.y + trigger.height;
        assert_eq!(list.y + shadow.top, bottom, "no gap, {width}");
        let (left, right) = (list.x + shadow.left, list.x + list.width - shadow.right);
        if at_its_start {
            assert_eq!(left, trigger.x, "{width}");
        } else {
            assert_eq!(right, trigger.x + trigger.width, "{width}");
        }
    }
}

/// A list as wide as its trigger needs its shadow's 8 px beyond the trigger's
/// end. With less it is narrower by what is wanting, and on its line still.
#[test]
fn a_list_at_the_windows_edge_is_narrower_by_what_its_shadow_wants() {
    let mut app = App::new();
    app.picker.width = Some(300.0);
    app.frame();
    app.click(app.trigger());
    let trigger = app.visible(&Id::new("sizes")).unwrap();
    for (beyond, wanting) in [(8.0, 0.0), (5.0, 3.0), (0.0, 8.0)] {
        app.size.width = trigger.x + trigger.width + beyond;
        app.frame();
        assert_eq!(app.list_width(), trigger.width - wanting, "{beyond}");
        let shadow = crate::popup_surface::shadow_padding();
        let list = app.window.anchors().surfaces()[0];
        assert_eq!(list.x + shadow.left, trigger.x, "{beyond}");
    }
}

/// A trigger at the window's left edge: the list's shadow needs 8 px there, so
/// the list ends with its trigger and is narrower by those 8 px
#[test]
fn a_list_at_the_windows_left_edge_ends_with_its_trigger() {
    use crate::window::fixture::Mounted;
    let view = || {
        let sizes = Dropdown::new(numbered(["Small", "Medium"]), &0, Message::Size);
        sizes.element_of_width("sizes", 300.0)
    };
    // The trigger is as wide as the window but for the list's shadow, so that
    // the list has no more room from its start than from its end
    let mut window = Mounted::new(Size::new(308.0, 300.0));
    window.press(&view, Point::new(20.0, 10.0), mouse::Button::Left);
    let card = window.menu_card().expect("the list is open");
    assert_eq!((card.x, card.x + card.width), (8.0, 300.0));
}

#[test]
fn the_keyboard_opens_navigates_and_chooses() {
    use keyboard::key::Named;
    let mut app = App::new();
    app.selected = 1;
    app.frame();
    app.focus(trigger_id("sizes"));
    app.named(Named::Enter);
    assert!(app.is_dropdown_open(), "Enter opens the list");
    assert_eq!(app.window.declared().unwrap().entry(), Entry::Keyboard);
    assert_eq!(
        app.focused(),
        Some(app.option_id("Medium")),
        "the keyboard's target starts on the selected option"
    );
    app.named(Named::ArrowUp);
    assert_eq!(app.focused(), Some(app.option_id("Small")));
    assert!(app.app.is_empty(), "moving chooses nothing");
    app.named(Named::Enter);
    assert_eq!(app.app, [Message::Size(0)]);
    assert!(!app.is_dropdown_open());
}

/// Enter held on an option chooses it once, and does not open the list again
#[test]
fn a_held_key_chooses_an_option_once() {
    use keyboard::key::Named;
    let mut app = App::new();
    app.focus(trigger_id("sizes"));
    app.named(Named::Enter);
    app.named(Named::ArrowDown);
    for repeat in [false, true, true] {
        let enter = keyboard::Key::Named(Named::Enter);
        app.send(&[crate::switch_tests::key(
            enter,
            keyboard::Modifiers::empty(),
            repeat,
        )]);
        app.frame();
        assert!(!app.is_dropdown_open(), "{repeat}");
    }
    assert_eq!(app.app, [Message::Size(1)]);
}

#[test]
fn a_disabled_option_explains_itself_and_cannot_be_chosen() {
    use keyboard::key::Named;
    let mut app = App::new();
    app.click(app.trigger());
    app.named(Named::ArrowDown);
    app.named(Named::ArrowDown);
    let large = app.option_id("Large");
    assert_eq!(
        app.focused(),
        Some(large.clone()),
        "a disabled row is inspectable"
    );
    app.key(
        keyboard::Key::Character("h".into()),
        keyboard::Modifiers::ALT,
    );
    assert!(
        app.window.anchors().information_visible(&large),
        "Alt+H shows why at once"
    );
    app.named(Named::Enter);
    assert!(app.app.is_empty(), "it does nothing: {:?}", app.app);
}

#[test]
fn preferred_width_includes_hidden_icons() {
    let small = || Choice::new(0, "Small");
    let large = || Choice::new(1, "Extra large");
    let text_width = Dropdown::new([small(), large()], &0, Message::Size).preferred_width();
    let large = large().icon(icon("view-list-symbolic"));
    let decorated = Dropdown::new([small(), large], &0, Message::Size);
    let decorated = decorated.reveal_after(1, "More sizes");
    let icon_width = icon_size() + crate::spacing::SPACE_XXS;
    assert_eq!(decorated.preferred_width(), text_width + icon_width);
}

// The closed text follows the interface size: at a larger one the trigger
// is wider, by what the style measures, and it stays a control high, the
// style's line inside it.
#[test]
fn the_interface_size_controls_the_preferred_width_and_the_trigger_stays_a_control() {
    use crate::text_style::tests::WithInterfaceSize;
    use crate::view::InterfaceSize;
    let source = Id::new("sizes");
    let mut widths = Vec::new();
    // A control's height at each size: the Interface line and 12
    for (size, control) in [
        (InterfaceSize::Fourteen, 32.0),
        (InterfaceSize::Sixteen, 34.0),
        (InterfaceSize::Eighteen, 36.0),
    ] {
        let _size = WithInterfaceSize::set(size);
        let app = App::new();
        let shown = app.visible(&source).unwrap();
        let sizes = Dropdown::new(numbered(["Small", "Medium", "Large"]), &0, Message::Size);
        assert_eq!(shown.width, sizes.preferred_width(), "{size:?}");
        let text = TEXT.width_of("Medium");
        // The words, the caret's gap, the caret (letter-sized: the size
        // and 2) and the two sides
        let caret = f32::from(size.pixels()) + 2.0;
        assert_eq!(shown.width, (text + 4.0 + caret + 16.0).ceil(), "{size:?}");
        assert_eq!(control, TEXT.line() + 12.0, "{size:?}");
        assert_eq!(shown.height, control, "{size:?}: {shown:?}");
        widths.push(shown.width);
    }
    assert!(
        widths.windows(2).all(|pair| pair[0] < pair[1]),
        "wider at a larger interface size: {widths:?}"
    );
}

// The face draws its text itself, in the Interface style: the label's box
// is the style's line high, at every interface size.
#[test]
fn the_closed_text_is_in_the_interface_style() {
    use crate::text_style::tests::WithInterfaceSize;
    assert_eq!(TEXT, TextStyle::Interface);
    for size in crate::view::InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let face = Face::new(
            "Medium".into(),
            None,
            FaceWidth::Given(Length::Shrink),
            false,
        );
        assert_eq!(face.label_width(), TEXT.width_of("Medium"), "{size:?}");
        let parts = face.parts(Rectangle::with_size(Size::new(200.0, 32.0)));
        assert_eq!(parts.label.height, TEXT.line(), "{size:?}");
    }
}

#[test]
fn a_narrow_icon_face_gives_the_label_room_and_keeps_the_caret_inside() {
    let app = App::new();
    let mut face = Face::new(
        "Medium".into(),
        Some(icon("view-list-symbolic")),
        FaceWidth::Given(Length::Fixed(160.0)),
        false,
    );
    let prefix_width = Face::prefix_width();
    let mut tree = Tree::new(&face as &dyn Widget<Toggle, Theme, Renderer>);
    let mut layout_at = |width| {
        let limits = layout::Limits::new(Size::ZERO, Size::new(width, 100.0));
        let node = Widget::<Toggle, _, _>::layout(&mut face, &mut tree, &app.renderer, &limits);
        (
            Layout::new(&node).bounds(),
            face.parts(Layout::new(&node).bounds()),
        )
    };

    let (normal, parts) = layout_at(200.0);
    let icon = parts.leading.unwrap();
    assert_eq!(icon.x, normal.x + crate::spacing::SPACE_XXS);
    assert_eq!(parts.label.x - (icon.x + icon.width), icon_gap());

    let (narrow, parts) = layout_at(icon_size() + prefix_width);
    assert!(parts.leading.is_none());
    assert!(parts.label.width >= prefix_width);
    assert!(parts.label.x < narrow.x + crate::spacing::SPACE_XXS);
    let caret = parts.caret.unwrap();
    assert!(caret.x >= parts.label.x + parts.label.width);
    assert!(caret.x + caret.width <= narrow.x + narrow.width);

    let (tiny, parts) = layout_at(12.0);
    assert_eq!(tiny.width, 12.0);
    assert!(parts.leading.is_none() && parts.caret.is_none());
    assert!(parts.label.width > 0.0 && parts.label.width <= tiny.width);
}

#[test]
fn the_caret_waits_for_a_readable_prefix_at_each_interface_size() {
    use crate::text_style::tests::WithInterfaceSize;
    for size in crate::view::InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let prefix_width = TEXT.width_of("MM…").ceil();
        let breakpoint = icon_size() + prefix_width;
        for label in ["Default", "On"] {
            let face = Face::new(label.into(), None, FaceWidth::Given(Length::Shrink), false);
            let at = |width| face.parts(Rectangle::with_size(Size::new(width, 40.0)));
            assert!(at(breakpoint - 1.0).caret.is_none());
            // The caret is letter-sized beside the face's text: 16, 18, 20
            let letter = f32::from(size.pixels()) + 2.0;
            assert_eq!(
                at(breakpoint).caret.map(|caret| caret.size()),
                Some(Size::new(letter, letter)),
                "{size:?}"
            );
        }
        let face = Face::new(
            "A longer choice".into(),
            None,
            FaceWidth::Given(Length::Shrink),
            false,
        );
        let parts = face.parts(Rectangle::with_size(Size::new(breakpoint, 40.0)));
        assert!(parts.label.width >= prefix_width);
    }
}

#[test]
fn a_text_trigger_opens_as_the_pointer_goes_down_and_takes_the_release() {
    use cosmic::iced::event::Status;
    let mut app = App::new();
    let face = Face::new("Small".into(), None, FaceWidth::Given(100.0.into()), false);
    let mut ui = UserInterface::build(
        trigger(face, trigger_id("sizes"), Some(Toggle), shows("Small")),
        SIZE,
        Default::default(),
        &mut app.renderer,
    );
    let mut messages = Vec::new();
    let (_, statuses) = ui.update(
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
        mouse::Cursor::Available(Point::new(10.0, 10.0)),
        &mut app.renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut messages,
    );
    assert_eq!(statuses, [Status::Captured, Status::Captured]);
    assert_eq!(messages, [Toggle]);
}

#[test]
fn icon_choices_measure_the_theme_gap_and_keep_the_width_across_selections() {
    let mut app = App::new();
    let source = Id::new("sizes");
    let text = app.visible(&source).unwrap();
    app.picker.icons = true;
    app.frame();
    let with_icon = app.visible(&source).unwrap();
    let expected_increase = icon_size() + crate::spacing::SPACE_XXS;
    assert!((with_icon.width - text.width - expected_increase).abs() < 0.5);
    assert_eq!(with_icon.height, text.height);

    app.click(app.trigger());
    let widest = with_icon.width;
    assert!(
        app.declared_list()
            .rows()
            .iter()
            .all(|row| { matches!(row, Row::Item(item) if item.icon.is_some()) })
    );
    assert!(app.list_width() >= widest);
    app.click(app.option("Medium").center());
    assert_eq!(app.app, [Message::Size(1)]);
    assert_eq!(app.visible(&source).unwrap().width, widest);

    app.picker.width = Some(128.0);
    app.frame();
    app.click(app.trigger());
    assert_eq!(app.visible(&source).unwrap().width, 128.0);
    assert!(app.list_width() >= 128.0);
}

/// The list is as wide as its trigger is drawn, where its rows need less:
/// a dropdown that fills its row is as wide as the window gives it, and its
/// open list follows it when the window is resized
#[test]
fn the_list_follows_a_trigger_that_fills_its_row() {
    let mut app = App::new();
    app.picker.labels = Some(&["On", "Off"]);
    app.picker.fills = true;
    app.frame();
    app.click(app.trigger());
    let mut seen = Vec::new();
    for width in [500.0, 800.0, 400.0] {
        app.size.width = width;
        app.frame();
        assert!(app.is_dropdown_open(), "in a window {width} wide");
        let trigger = app.visible(&Id::new("sizes")).unwrap().width;
        assert_eq!(app.list_width(), trigger, "in a window {width} wide");
        seen.push(trigger);
    }
    assert_eq!(seen, [400.0, 700.0, 300.0]);
}

/// It is the trigger's whole box that the list is as wide as, and not the
/// part of it in view
#[test]
fn the_list_is_as_wide_as_a_trigger_that_is_partly_in_view() {
    let mut app = App::new();
    app.picker.labels = Some(&["On", "Off"]);
    app.picker.width = Some(300.0);
    app.picker.scroller = Some(120.0);
    app.frame();
    app.click(app.trigger());
    assert_eq!(app.visible(&Id::new("sizes")).unwrap().width, 120.0);
    assert_eq!(app.list_width(), 300.0);
}

#[test]
fn disclosure_replaces_its_row_in_the_same_list_and_resets_on_reopen() {
    use keyboard::key::Named;
    let mut app = App::new();
    app.picker.reveal = Some(1);
    app.frame();
    app.click(app.trigger());
    let open = app.window.declared().map(|open| open.source().clone());
    assert!(app.visible_option("Medium").is_none());
    let list = app.declared_list();
    let [Row::Item(_), Row::More(label, hidden)] = list.rows() else {
        panic!("the declaration includes the choices behind the disclosure");
    };
    assert_eq!(label, "More sizes");
    assert!(matches!(
        hidden.rows(),
        [Row::Item(medium), Row::Item(large)]
            if medium.message == Message::Size(1) && large.message == Message::Size(2)
    ));

    let disclosure = app.more().center();
    app.cursor = mouse::Cursor::Available(disclosure);
    app.send(&[Event::Mouse(mouse::Event::CursorMoved {
        position: disclosure,
    })]);
    app.frame();
    assert!(app.visible_option("Medium").is_none());
    app.click(disclosure);
    assert_eq!(
        app.window.declared().map(|open| open.source().clone()),
        open
    );
    assert_eq!(app.window.anchors().surfaces().len(), 1);
    assert!(app.visible_more().is_none());
    assert!(app.option("Small").y < app.option("Medium").y);
    assert!(app.option("Medium").y < app.option("Large").y);
    assert_eq!(app.selected, 0);
    assert!(app.app.is_empty());

    app.named(Named::Escape);
    assert!(!app.is_dropdown_open());
    app.focus(trigger_id("sizes"));
    app.key(
        keyboard::Key::Character(" ".into()),
        keyboard::Modifiers::empty(),
    );
    assert_eq!(app.focused(), Some(app.option_id("Small")));
    assert!(app.visible_option("Medium").is_none());
    app.named(Named::End);
    assert_eq!(
        app.focused(),
        Some(app.row(more_key(None, "More sizes", 0)))
    );
    app.named(Named::Enter);
    assert_eq!(app.window.anchors().surfaces().len(), 1);
    assert_eq!(app.focused(), Some(app.option_id("Medium")));
    assert!(app.app.is_empty());
    app.named(Named::End);
    assert_eq!(app.focused(), Some(app.option_id("Large")));
    app.named(Named::Enter);
    assert!(app.app.is_empty());
    app.named(Named::ArrowUp);
    assert_eq!(app.focused(), Some(app.option_id("Medium")));
    app.named(Named::Enter);
    assert_eq!(app.app, [Message::Size(1)]);
    assert!(!app.is_dropdown_open());
}

#[test]
fn locking_an_open_dropdown_removes_its_menu_and_activation() {
    use keyboard::key::Named;
    let mut app = App::new();
    let trigger = app.trigger();
    app.click(trigger);
    assert!(app.is_dropdown_open());
    app.picker.locked = true;
    app.frame();
    assert!(!app.is_dropdown_open());
    app.click(trigger);
    app.focus(trigger_id("sizes"));
    assert_ne!(app.focused(), Some(trigger_id("sizes")));
    app.named(Named::Enter);
    assert!(!app.is_dropdown_open());
    assert!(app.app.is_empty());
}

/// Pin: the trigger is its text, a 4 px gap and a 16 px
/// caret, inside 8 px at the sides, and a control high (32 at 14), the
/// style's line inside it
#[test]
fn pin_trigger_geometry() {
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let text = TEXT.width_of("Medium");
    assert_eq!(
        trigger_width(&["Medium"]),
        (text + 4.0 + 16.0 + 16.0).ceil()
    );
    let renderer = renderer();
    let mut face = Face::new(
        "Medium".into(),
        None,
        FaceWidth::Given(Length::Shrink),
        false,
    );
    let mut tree = Tree::new(&face as &dyn Widget<Toggle, Theme, Renderer>);
    let node = Widget::<Toggle, _, _>::layout(
        &mut face,
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(500.0, 500.0)),
    );
    assert_eq!(node.size().width, text.round() + 4.0 + 16.0 + 16.0);
    assert_eq!(node.size().height, 32.0);
}

// The trigger is a control high, the Interface line and 12, at every
// interface size.
#[test]
fn the_trigger_is_a_control_high_at_every_interface_size() {
    use crate::text_style::tests::WithInterfaceSize;
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    for size in crate::view::InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        let mut face = Face::new(
            "Medium".into(),
            None,
            FaceWidth::Given(Length::Shrink),
            false,
        );
        let mut tree = Tree::new(&face as &dyn Widget<Toggle, Theme, Renderer>);
        let node = Widget::<Toggle, _, _>::layout(
            &mut face,
            &mut tree,
            &renderer,
            &Limits::new(Size::ZERO, Size::new(500.0, 500.0)),
        );
        assert_eq!(node.size().height, TEXT.line() + 12.0, "{size:?}");
    }
}

// A dropdown that is kept while the interface size changes (a view kept by
// the toolkit's `lazy`) keeps no measurement: it is laid out and drawn as
// text is set then, measured and drawn alike.
#[test]
fn a_face_kept_across_a_change_keeps_no_measurement() {
    use crate::text_style::tests::WithInterfaceSize;
    use crate::view::InterfaceSize;
    let made = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let face = Face::new(
        "Medium".into(),
        None,
        FaceWidth::Given(Length::Shrink),
        false,
    );
    let before = face.label_width();
    drop(made);
    let _later = WithInterfaceSize::set(InterfaceSize::Eighteen);
    assert!(face.label_width() > before);
    assert_eq!(face.label_width(), TEXT.width_of("Medium"));
    let parts = face.parts(Rectangle::with_size(Size::new(200.0, 36.0)));
    assert_eq!(parts.label.height, TEXT.line());
}

// The same of a dropdown's own width. A dropdown that is given no width is
// as wide as its choices need, and that is asked when it is laid out: one
// built at 14 and laid out at 18 is as wide as one built at 18, and the
// list it declares is told that width.
#[test]
fn a_dropdown_kept_across_a_change_is_as_wide_as_its_choices_need_then() {
    use crate::text_style::tests::WithInterfaceSize;
    use crate::view::InterfaceSize;
    use cosmic::iced::advanced::layout::Limits;
    let renderer = renderer();
    let sizes = || Dropdown::new(numbered(["Small", "Medium", "Large"]), &0, Message::Size);
    let made = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let at_fourteen = sizes().preferred_width();
    let mut kept: Element<'_, Message> = sizes().element("sizes");
    drop(made);
    let _later = WithInterfaceSize::set(InterfaceSize::Eighteen);
    let wanted = sizes().preferred_width();
    assert!(wanted > at_fourteen);
    let mut tree = Tree::new(kept.as_widget());
    // Measured alone, in no window, so that its list is declared to none
    let _measured = crate::layout::speculate();
    let node = kept.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(500.0, 500.0)),
    );
    assert_eq!(node.size().width, wanted);
}

/// A value that has too little room ends in an ellipsis, and nothing of it is
/// drawn beyond its room: where a tall letter would stand at the end of the room
/// there are dots on the baseline
#[test]
fn a_value_without_its_room_ends_in_an_ellipsis() {
    use cosmic::iced::advanced::renderer::Headless as _;
    use cosmic::iced::{Color, Element};
    let mut renderer = renderer();
    let size = Size::new(100, 32);
    let bounds = Rectangle::with_size(Size::new(100.0, 32.0));
    let width = || FaceWidth::Given(Length::Fill);
    let face = || Face::new("HHHHHHHHHHHHHHHHHHHH".into(), None, width(), false);
    let label = face().parts(bounds).label;
    assert!(face().label_width() > label.width);
    let element: Element<'_, (), Theme, Renderer> = Element::new(face());
    let mut ui = UserInterface::build(element, bounds.size(), Default::default(), &mut renderer);
    let style = renderer::Style {
        text_color: Color::WHITE,
        ..renderer::Style::default()
    };
    ui.draw(
        &mut renderer,
        &Theme::light(),
        &style,
        mouse::Cursor::Unavailable,
    );
    let pixels = renderer.screenshot(size, 1.0, Color::BLACK);
    let inked = |from: Point, to: Point| {
        let (across, down) = (
            from.x as usize..to.x as usize,
            from.y as usize..to.y as usize,
        );
        down.flat_map(|y| across.clone().map(move |x| (y * 100 + x) * 4))
            .any(|at| pixels[at] > 0)
    };
    // The room's last pixels hold the dots, which are low in the line
    let (end, middle) = (label.x + label.width, label.y + label.height / 2.0);
    let dots = end - TEXT.width_of("\u{2026}");
    assert!(inked(
        Point::new(label.x, label.y),
        Point::new(dots, middle)
    ));
    assert!(!inked(Point::new(dots, 0.0), Point::new(end, middle)));
    assert!(inked(Point::new(dots - 4.0, middle), Point::new(end, 32.0)));
}

/// The words a view has laid out, each with where
#[derive(Default)]
struct Texts(Vec<(String, Rectangle)>);

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.push((text.to_owned(), bounds));
    }
}

/// The trigger is as wide as its widest option in the Interface style, and
/// the open list as wide as the trigger or as its own rows need, whichever
/// is more; the rows are in that style too (a chosen one emphasised), so at
/// every interface size every option is whole on one line of its row, in
/// its style.
#[test]
fn every_option_fits_its_list_on_one_line_at_every_interface_size() {
    use crate::text_style::TextStyle;
    use crate::view::InterfaceSize;
    for size in [
        InterfaceSize::Fourteen,
        InterfaceSize::Sixteen,
        InterfaceSize::Eighteen,
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        // Each option chosen in turn: the chosen one is emphasised, and wider
        for selected in 0..LONG.len() {
            let mut app = App::new();
            app.picker.long = true;
            app.selected = selected;
            app.frame();
            let trigger = app.trigger();
            app.click(trigger);
            assert!(app.is_dropdown_open(), "{size:?}");
            let mut texts = Texts::default();
            app.operate(&mut texts);
            for (index, option) in LONG.into_iter().enumerate() {
                let row = app.option(option);
                // The closed face draws its value itself, so the only text
                // of these words in the tree is the row's
                let (_, text) = texts
                    .0
                    .iter()
                    .find(|(words, _)| words == option)
                    .unwrap_or_else(|| panic!("{option} is drawn as text at {size:?}"));
                let style = if index == selected {
                    TextStyle::InterfaceEmphasised
                } else {
                    TextStyle::Interface
                };
                assert_eq!(
                    text.height,
                    style.line(),
                    "{option} is on one line at {size:?}, option {selected} chosen"
                );
                assert!(
                    text.width + 0.5 >= style.width_of(option),
                    "{option} is whole at {size:?}, option {selected} chosen: {text:?} against {}",
                    style.width_of(option)
                );
                assert!(
                    text.x >= row.x && text.x + text.width <= row.x + row.width + 0.5,
                    "{option} is inside its row at {size:?}: {text:?} in {row:?}"
                );
            }
        }
    }
}

/// Each of `visible`, in the open list of `app`'s dropdown, is whole on one
/// line of its row in the style it is drawn in (the chosen one emphasised)
fn assert_whole_in_the_list(app: &mut App, visible: &[&str], chosen: usize, case: &str) {
    app.frame();
    let trigger = app.trigger();
    app.click(trigger);
    assert!(app.is_dropdown_open(), "{case}");
    assert_whole(app, visible, chosen, case);
}

/// The same of a list that is open
fn assert_whole(app: &mut App, visible: &[&str], chosen: usize, case: &str) {
    use crate::text_style::TextStyle;
    let mut texts = Texts::default();
    app.operate(&mut texts);
    for (index, option) in visible.iter().enumerate() {
        let row = app.option(option);
        let (_, text) = texts
            .0
            .iter()
            .find(|(words, _)| words == option)
            .unwrap_or_else(|| panic!("{option} is drawn as text, {case}"));
        let style = if index == chosen {
            TextStyle::InterfaceEmphasised
        } else {
            TextStyle::Interface
        };
        assert_eq!(text.height, style.line(), "{option} is on one line, {case}");
        assert!(
            text.width + 0.5 >= style.width_of(option),
            "{option} is whole, {case}: {text:?} against {}",
            style.width_of(option)
        );
        assert!(
            text.x >= row.x && text.x + text.width <= row.x + row.width + 0.5,
            "{option} is inside its row, {case}: {text:?} in {row:?}"
        );
    }
}

/// A long option that is chosen is emphasised, and so wider than the
/// trigger measured it: the list is as wide as its rows need
#[test]
fn a_long_chosen_option_fits_its_list() {
    const OPTIONS: [&str; 2] = [
        "Never",
        "Only when the window is in front and nothing else has asked",
    ];
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let mut app = App::new();
        app.size = Size::new(1200.0, 500.0);
        app.picker.labels = Some(&OPTIONS);
        app.selected = 1;
        assert_whole_in_the_list(&mut app, &OPTIONS, 1, &format!("{size:?}"));
    }
}

/// An icon on one option gives every row of the list the icon's column,
/// which the trigger counts only for the option that has the icon
#[test]
fn an_option_without_an_icon_fits_a_list_with_an_icon_column() {
    const OPTIONS: [&str; 2] = ["Small", "Extra large"];
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for chosen in 0..OPTIONS.len() {
            let mut app = App::new();
            app.picker.labels = Some(&OPTIONS);
            app.picker.first_icon = true;
            app.selected = chosen;
            assert_whole_in_the_list(&mut app, &OPTIONS, chosen, &format!("{size:?}"));
        }
    }
}

/// The widest option fits a list whose rest is not revealed
#[test]
fn the_widest_option_fits_a_collapsed_list() {
    const OPTIONS: [&str; 3] = ["Extra large", "Small", "Tiny"];
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for chosen in 0..2 {
            let mut app = App::new();
            app.picker.labels = Some(&OPTIONS);
            app.picker.reveal = Some(2);
            app.selected = chosen;
            assert_whole_in_the_list(&mut app, &OPTIONS[..2], chosen, &format!("{size:?}"));
        }
    }
}

/// Revealing the rest of a list changes its height and never its width
/// (rule 8b): the list is measured with the rest shown and hidden. Three
/// lists: the widest option is shown from the start; the row that reveals
/// the rest is the widest text; a long chosen option is among the rest.
/// Before and after, every option shown is whole on one line.
#[test]
fn revealing_the_rest_changes_a_lists_height_and_never_its_width() {
    const WIDEST_SHOWN: [&str; 3] = ["Extra large", "Small", "Tiny"];
    const SHORT: [&str; 3] = ["S", "M", "L"];
    const LONG_HIDDEN: [&str; 3] = [
        "Small",
        "Tiny",
        "Only when the window is in front and nothing else has asked",
    ];
    let cases: [(&'static [&'static str], usize, usize); 3] =
        [(&WIDEST_SHOWN, 2, 0), (&SHORT, 1, 0), (&LONG_HIDDEN, 2, 2)];
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for (options, shown, chosen) in cases {
            let case = format!("{options:?} at {size:?}");
            let mut app = App::new();
            app.size = Size::new(1200.0, 500.0);
            app.picker.labels = Some(options);
            app.picker.reveal = Some(shown);
            app.selected = chosen;
            assert_whole_in_the_list(&mut app, &options[..shown], chosen, &case);
            let (first, more) = (app.option(options[0]), app.more());
            assert_eq!(first.width, more.width, "{case}");
            app.click(more.center());
            assert!(app.visible_more().is_none(), "{case}");
            assert_whole(&mut app, options, chosen, &case);
            let after = app.option(options[0]);
            assert_eq!(after.width, first.width, "the rows are as wide, {case}");
            assert_eq!(after.x, first.x, "and where they were, {case}");
            // The rest stands where the row that revealed it stood
            let revealed = app.option(options[shown]);
            assert_eq!(revealed.y, more.y, "{case}");
            assert!(app.visible_option(options[2]).is_some(), "{case}");
        }
    }
}

/// Twenty options, the second the widest: more than a window 300 high shows
const TWENTY: [&str; 20] = [
    "With an icon",
    "The widest option of them all, with no icon",
    "Three",
    "Four",
    "Five",
    "Six",
    "Seven",
    "Eight",
    "Nine",
    "Ten",
    "Eleven",
    "Twelve",
    "Thirteen",
    "Fourteen",
    "Fifteen",
    "Sixteen",
    "Seventeen",
    "Eighteen",
    "Nineteen",
    "Twenty",
];

/// The same when the revealed list has to scroll: a list with a row that
/// reveals the rest counts the scrollbar's column in its width in both
/// forms, so the card is as wide after as before. Its rows start where they
/// started and give the column to the scrollbar, and each is still whole on
/// one line. One option has an icon, so every row has the icon's column.
#[test]
fn revealing_a_rest_that_has_to_scroll_changes_no_cards_width() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let case = format!("at {size:?}");
        let mut app = App::new();
        app.size = Size::new(1200.0, 300.0);
        app.picker.labels = Some(&TWENTY);
        app.picker.first_icon = true;
        app.picker.reveal = Some(3);
        assert_whole_in_the_list(&mut app, &TWENTY[..3], 0, &case);
        let (first, more) = (app.option(TWENTY[0]), app.more());
        let collapsed = app.list_width();
        assert_eq!(first.width, more.width, "{case}");
        app.click(more.center());
        assert!(app.visible_more().is_none(), "{case}");
        assert!(
            app.visible_option("Twenty").is_none(),
            "the revealed list scrolls, {case}"
        );
        assert_whole(&mut app, &TWENTY[..3], 0, &case);
        let after = app.option(TWENTY[0]);
        assert_eq!(after.x, first.x, "the rows start where they did, {case}");
        assert_eq!(
            after.width,
            first.width - crate::scroll::SCROLLBAR_WIDTH,
            "and give the scrollbar its column, {case}"
        );
        assert_eq!(
            app.list_width(),
            collapsed,
            "the card is as wide in both forms, {case}"
        );
    }
}

/// A list too long for its window scrolls, and its scrollbar has a column
/// of its own beside the rows, which the list counts in its width: the
/// widest option is whole on one line there too. One option has an icon, so
/// every row has the icon's column, and the widest has none.
#[test]
fn the_widest_option_fits_a_list_that_scrolls() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for chosen in 0..2 {
            let case = format!("{chosen} chosen at {size:?}");
            let mut app = App::new();
            app.size = Size::new(1200.0, 300.0);
            app.picker.labels = Some(&TWENTY);
            app.picker.first_icon = true;
            app.selected = chosen;
            assert_whole_in_the_list(&mut app, &TWENTY[..3], chosen, &case);
            assert!(
                app.visible_option("Twenty").is_none(),
                "the list scrolls, {case}"
            );
        }
    }
}

/// A measurement: what the face's asking the icon theme for its caret at
/// each draw costs, after the first time, against drawing the face
#[test]
#[ignore = "a measurement: prints times, asserts nothing"]
fn the_cost_of_asking_for_the_caret_at_each_draw() {
    use cosmic::iced::advanced::renderer::Headless as _;
    let _ = Face::caret();
    let start = Instant::now();
    for _ in 0..10_000 {
        std::hint::black_box(Face::caret());
    }
    let lookup = start.elapsed() / 10_000;
    let mut renderer = renderer();
    let theme = cosmic::Theme::light();
    let mut cache = user_interface::Cache::default();
    let start = Instant::now();
    for _ in 0..1_000 {
        let face = Face::new(
            "After five minutes".into(),
            None,
            FaceWidth::Given(Length::Shrink),
            false,
        );
        let face = trigger(
            face,
            widget::Id::unique(),
            Some(Toggle),
            shows("After five minutes"),
        );
        let mut ui = UserInterface::build(face, Size::new(300.0, 60.0), cache, &mut renderer);
        ui.draw(
            &mut renderer,
            &theme,
            &cosmic::iced::advanced::renderer::Style {
                icon_color: cosmic::iced::Color::BLACK,
                text_color: cosmic::iced::Color::BLACK,
                scale_factor: 1.0,
            },
            mouse::Cursor::Unavailable,
        );
        cache = ui.into_cache();
        std::hint::black_box(renderer.screenshot(
            Size::new(300, 60),
            1.0,
            cosmic::iced::Color::WHITE,
        ));
    }
    let draw = start.elapsed() / 1_000;
    println!(
        "caret lookup after the first: {lookup:?}; a face built, drawn and rendered: {draw:?}"
    );
    println!("the caret found: {}", Face::caret().is_some());
}

// Assistive technology is told a box that opens a list and the value it shows,
// and one that is locked is disabled. A click it asks for is a press, once, on
// the one it asks it of.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_the_value_and_can_open_the_list() {
    use cosmic::iced::advanced::Shell;
    use iced_accessibility::accesskit::{Action, ActionRequest, HasPopup, NodeId, Role, TreeId};
    let node = layout::Node::new(Size::new(120.0, control_height()));
    for opens in [true, false] {
        let width = FaceWidth::Given(Length::Fill);
        let face = Face::new("Lined".to_owned(), None, width, !opens);
        let own = widget::Id::unique();
        let mut face = trigger(face, own.clone(), opens.then_some(1_u8), shows("Lined"));
        let mut tree = Tree::new(&face as &dyn Widget<u8, Theme, Renderer>);
        let (at, unseen) = (Layout::new(&node), mouse::Cursor::Unavailable);
        let told = face.a11y_nodes(at, &tree, unseen);
        let said = told.root()[0].node();
        assert_eq!(said.role(), Role::ComboBox);
        assert_eq!(said.value(), Some("Lined"));
        assert_eq!(said.has_popup(), Some(HasPopup::Listbox));
        assert_eq!(said.is_disabled(), !opens);
        assert_eq!(said.supports_action(Action::Click), opens);
        for (id, is_its_own) in [(own, true), (widget::Id::unique(), false)] {
            let request = ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(0),
                data: None,
            };
            let mut sent = Vec::new();
            face.update(
                &mut tree,
                &Event::A11y(id, request),
                at,
                unseen,
                &crate::test_renderer::renderer(),
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Shell::new(&mut sent),
                &Rectangle::INFINITE,
            );
            assert_eq!(sent.len(), usize::from(opens && is_its_own));
        }
    }
}

/// The trigger answers the pointer as it does at any other time while its list is
/// open, and while a press stands on it: a pick list has no look for either
#[test]
fn an_open_dropdown_goes_on_answering_the_pointer() {
    let mut app = App::new();
    let at = app.trigger();
    // The border, on which no word or caret stands
    let edge = Point::new(at.x, at.y - control_height() / 2.0);
    let (away, over) = (mouse::Cursor::Unavailable, mouse::Cursor::Available(at));
    let (resting, hovered) = (app.drawn_under(away, edge), app.drawn_under(over, edge));
    assert_ne!(resting, hovered);
    app.click(at);
    assert!(app.is_dropdown_open());
    assert_eq!(app.drawn_under(away, edge), resting);
    assert_eq!(app.drawn_under(over, edge), hovered);
    let theme = Theme::light();
    assert_eq!(paint(State::Pressed, &theme), paint(State::Hovered, &theme));
}

/// Two dropdowns that share a row by portions have their shares of it
#[test]
fn a_dropdown_given_a_portion_has_its_share() {
    let face = |portion| {
        let width = FaceWidth::Given(Length::FillPortion(portion));
        let face = Face::new("Oak".into(), None, width, false);
        Element::<()>::new(trigger(face, widget::Id::unique(), Some(()), shows("Oak")))
    };
    let mut row = widget::row::with_children(vec![face(1), face(3)]).width(400.0);
    let mut tree = Tree::new(&row as &dyn Widget<(), Theme, Renderer>);
    let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0));
    let node = row.layout(&mut tree, &renderer(), &limits);
    let widths: Vec<_> = node
        .children()
        .iter()
        .map(|node| node.size().width)
        .collect();
    assert_eq!(widths, [100.0, 300.0]);
}
