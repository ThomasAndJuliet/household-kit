// SPDX-License-Identifier: GPL-3.0-only
//! The scrollable list through the actual native runtime and renderer:
//! what a virtualised list builds, the reading position it keeps, reveal
//! of items not built, and measurement that commits nothing.

// The process has one pin of the test fonts. With the feature `spec` the
// library has it, and pins where a style is asked for a font; without the
// feature the library has none, and this file's copy is the one.
#[cfg(not(feature = "spec"))]
#[path = "../src/test_fonts.rs"]
mod test_fonts;
#[cfg(feature = "spec")]
use household_widgets::spec as test_fonts;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cosmic::iced::advanced::layout::{Layout, Limits, Node};
use cosmic::iced::advanced::renderer::Style;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::widget::operation::Scrollable;
use cosmic::iced::advanced::widget::operation::{self, Focusable};
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::advanced::{Shell, Widget, clipboard};
use cosmic::iced::keyboard;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Length, Point, Rectangle, Size, Task, Vector, mouse};
use cosmic::{Element, Renderer, widget};
use household_widgets::layout;
use household_widgets::scroll_list::{
    Axis, ContentSummary, Estimate, EstimateClass, ItemSpec, ListAction, ListChild, ListState,
    Reveal, Segment, scroll_list,
};

#[derive(Clone, Debug)]
enum Message {
    List(ListAction),
    Pressed,
    Typed(String),
}

struct Board;
impl clipboard::Clipboard for Board {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        None
    }
    fn write(&mut self, _: clipboard::Kind, _: String) {}
}

const PAGE: f32 = 500.0;

struct Window {
    renderer: Renderer,
    cache: Cache,
    /// The window's size, `PAGE` tall unless a test changes it
    size: Size,
}

impl Window {
    fn new() -> Self {
        let renderer = crate::test_fonts::renderer().expect("the actual tiny-skia renderer");
        Self {
            renderer,
            cache: Cache::default(),
            size: Size::new(600.0, PAGE),
        }
    }

    /// Lay `content` out in the window, run `operation` on it,
    /// and deliver what it sends to `state`
    fn show(
        &mut self,
        state: &mut ListState<u64>,
        content: impl FnOnce(&ListState<u64>) -> Element<'_, Message>,
        operation: Option<&mut dyn Operation>,
    ) {
        drop(self.send(state, content, operation, &[]));
    }

    /// Lay `content` out, run `operation` on it, deliver `events` and then
    /// a redraw, apply the list's scroll reports to `state`, and return
    /// what else the list reported
    fn send(
        &mut self,
        state: &mut ListState<u64>,
        content: impl FnOnce(&ListState<u64>) -> Element<'_, Message>,
        operation: Option<&mut dyn Operation>,
        events: &[cosmic::iced::Event],
    ) -> Vec<ListAction> {
        let messages = self.messages(state, content, operation, events);
        let mut reported = Vec::new();
        for message in messages {
            match message {
                Message::List(ListAction::Scrolled(viewport)) => {
                    drop(state.apply::<()>(ListAction::Scrolled(viewport)))
                }
                Message::List(action) => reported.push(action),
                Message::Pressed | Message::Typed(_) => {}
            }
        }
        reported
    }

    /// As [`Window::send`], but return every message without applying
    /// any, as the runtime does before it updates the app
    fn messages(
        &mut self,
        state: &ListState<u64>,
        content: impl FnOnce(&ListState<u64>) -> Element<'_, Message>,
        operation: Option<&mut dyn Operation>,
        events: &[cosmic::iced::Event],
    ) -> Vec<Message> {
        let mut messages = Vec::new();
        {
            let root = widget::container(content(state))
                .width(Length::Fill)
                .height(Length::Fill);
            let cache = std::mem::take(&mut self.cache);
            let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
            if let Some(operation) = operation {
                ui.operate(&self.renderer, operation);
            }
            for event in events {
                let _ = ui.update(
                    std::slice::from_ref(event),
                    mouse::Cursor::Available(Point::new(10.0, 10.0)),
                    &mut self.renderer,
                    &mut Board,
                    &mut messages,
                );
            }
            // A redraw reports the viewport, as the runtime's does
            let _ = ui.update(
                &[cosmic::iced::Event::Window(
                    cosmic::iced::window::Event::RedrawRequested(std::time::Instant::now()),
                )],
                mouse::Cursor::Available(Point::new(10.0, 10.0)),
                &mut self.renderer,
                &mut Board,
                &mut messages,
            );
            self.cache = ui.into_cache();
        }
        messages
    }

    /// Run the widget operations `task` asks for, one at a time, each in a
    /// frame of its own, as the runtime does once it has rebuilt the view;
    /// how many there were
    fn run(
        &mut self,
        state: &mut ListState<u64>,
        content: impl Fn(&ListState<u64>) -> Element<'_, Message>,
        task: Task<()>,
    ) -> usize {
        use cosmic::iced::futures::StreamExt;
        let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) else {
            return 0;
        };
        let mut ran = 0;
        while let Some(action) = cosmic::iced::futures::executor::block_on(stream.next()) {
            if let cosmic::iced::runtime::Action::Widget(mut operation) = action {
                self.show(state, &content, Some(operation.as_mut()));
                ran += 1;
            }
        }
        ran
    }
}

/// Where the scrollable `id`'s view stands, or a new offset for it
struct Offset {
    id: Id,
    y: Option<f32>,
    scroll_to: Option<f32>,
}

impl Operation for Offset {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.id) {
            self.y = Some(translation.y);
            if let Some(y) = self.scroll_to {
                state.scroll_to(AbsoluteOffset {
                    x: None,
                    y: Some(y),
                });
            }
        }
    }
}

/// `count` items, item `i` `height(i)` tall, behind a leading line. At
/// list revision `revision`, the items whose height is not 50 changed
fn list<'a>(
    state: &'a ListState<u64>,
    count: usize,
    revision: u64,
    virtualised: bool,
    height: impl Fn(usize) -> f32 + 'a,
) -> Element<'a, Message> {
    let spec = |i: usize| ItemSpec {
        key: i as u64,
        revision: if height(i) == 50.0 { 1 } else { revision },
        class: EstimateClass(0),
        gap: 10.0,
        shown: true,
        navigable: true,
    };
    scroll_list(state)
        .virtualised(virtualised)
        .spacing(10.0)
        .leading(widget::Space::new().width(Length::Fill).height(24))
        .items(
            revision,
            count,
            spec,
            |_| Estimate::Fixed { ems: 50.0 / 15.0 },
            |i| ListChild::new(widget::Space::new().width(Length::Fill).height(height(i))),
        )
        .on_action(Message::List)
        .into()
}

#[test]
fn a_virtualised_list_builds_only_what_is_near_the_view() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(
        &mut state,
        |state| list(state, 1000, 1, true, |_| 50.0),
        None,
    );
    window.show(
        &mut state,
        |state| list(state, 1000, 1, true, |_| 50.0),
        None,
    );
    let built = state.counts().built;
    assert!(
        built < 2 * 40,
        "about three pages of items each time, not all 1000: {built}"
    );
    assert!(
        state.content_extent() > 1000.0 * 40.0,
        "the content is as tall as every item, built or not"
    );
}

#[test]
fn an_ordinary_list_builds_every_item_and_measures_it() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(
        &mut state,
        |state| list(state, 100, 1, false, |_| 50.0),
        None,
    );
    assert_eq!(state.counts().built, 100);
    assert_eq!(state.measured_keys().len(), 100);
    // 24 leading, then 100 items of 50 with a gap of 10 above each
    assert!(
        (state.content_extent() - (24.0 + 100.0 * 60.0)).abs() < 0.5,
        "{}",
        state.content_extent()
    );
}

#[test]
fn the_reading_position_holds_when_items_above_grow() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(
        &mut state,
        |state| list(state, 200, 1, true, |_| 50.0),
        None,
    );
    let id = state.id().clone();
    let mut to = Offset {
        id: id.clone(),
        y: None,
        scroll_to: Some(3000.0),
    };
    window.show(
        &mut state,
        |state| list(state, 200, 1, true, |_| 50.0),
        Some(&mut to),
    );
    window.show(
        &mut state,
        |state| list(state, 200, 1, true, |_| 50.0),
        None,
    );
    let place = state.place().expect("a place once scrolled").key();
    let before = state.start_of(place).unwrap();
    // Items 42 to 46, above the view and built, turn out 100 px taller
    let mut look = Offset {
        id: id.clone(),
        y: None,
        scroll_to: None,
    };
    window.show(
        &mut state,
        |state| {
            list(state, 200, 2, true, |i| {
                if (42..47).contains(&i) { 150.0 } else { 50.0 }
            })
        },
        Some(&mut look),
    );
    let mut look = Offset {
        id,
        y: None,
        scroll_to: None,
    };
    window.show(
        &mut state,
        |state| {
            list(state, 200, 2, true, |i| {
                if (42..47).contains(&i) { 150.0 } else { 50.0 }
            })
        },
        Some(&mut look),
    );
    let after = state.start_of(place).unwrap();
    assert!(
        (after - before - 500.0).abs() < 0.5,
        "the place moved down by what grew above it: {before} → {after}"
    );
    let y = look.y.expect("the scrollable");
    assert!(
        (y - 3000.0 - (after - before)).abs() < 1.0,
        "the view followed it, so the same item stands at its top: {y}"
    );
}

#[test]
fn reveal_brings_an_item_not_built_into_view() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(
        &mut state,
        |state| list(state, 1000, 1, true, |_| 50.0),
        None,
    );
    assert!(
        !state.measured_keys().contains(&700),
        "far below the view, item 700 is not built"
    );
    drop(
        state
            .reveal::<()>(700, Reveal::Start { margin: 16.0 })
            .expect("item 700 is in the list"),
    );
    let mut look = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: None,
    };
    window.show(
        &mut state,
        |state| list(state, 1000, 1, true, |_| 50.0),
        None,
    );
    window.show(
        &mut state,
        |state| list(state, 1000, 1, true, |_| 50.0),
        Some(&mut look),
    );
    assert!(state.measured_keys().contains(&700), "built once revealed");
    let top = state.start_of(700).unwrap();
    let y = look.y.expect("the scrollable");
    assert!(
        (y - (top - 16.0)).abs() < 1.0,
        "its top 16 px below the view's: {y} for {top}"
    );
}

/// What the caller estimates a line of [`lines`] to be high, before one is
/// laid out: 30, which a line of interface text is at no interface size
const LINE_ESTIMATE: f32 = 30.0;

/// A thousand lines of text in the Interface style, virtualised
fn lines(state: &ListState<u64>) -> Element<'_, Message> {
    use household_widgets::view::TextStyle;
    let spec = |i: usize| ItemSpec {
        key: i as u64,
        revision: 1,
        class: EstimateClass(0),
        gap: 0.0,
        shown: true,
        navigable: true,
    };
    scroll_list(state)
        .virtualised(true)
        .items(
            1,
            1000,
            spec,
            |_| Estimate::Fixed {
                ems: LINE_ESTIMATE / 15.0,
            },
            |i| ListChild::new(TextStyle::Interface.text(format!("Line {i}"))),
        )
        .on_action(Message::List)
        .into()
}

// An item's extent is kept from the layout that measured it, for as long
// as the item would be laid out the same again. A line of interface text
// is as high as the interface size makes it, so after a change of that
// size nothing measured before it is kept: an item in view is laid out
// again, and an item out of view is what the caller estimates it to be, as
// in a list never laid out, and not the height it or its like had at the
// old size.
#[test]
fn an_extent_does_not_outlast_the_interface_size() {
    use household_widgets::view::{InterfaceSize, TextStyle, interface_size, set_interface_size};
    // The interface size is put back when the test ends, when it fails too:
    // the runner may give this thread to another test.
    struct PutBack(InterfaceSize);
    impl Drop for PutBack {
        fn drop(&mut self) {
            set_interface_size(self.0);
        }
    }
    let _put_back = PutBack(interface_size());
    let mut window = Window::new();
    let mut state = ListState::new();
    let high = |state: &ListState<u64>, key: u64| {
        state.start_of(key + 1).unwrap() - state.start_of(key).unwrap()
    };
    window.show(&mut state, lines, None);
    assert!(state.measured_keys().contains(&0));
    assert_eq!(high(&state, 0), TextStyle::Interface.line());
    // Item 700 is brought into view; item 0, now out of view, keeps the
    // extent it was laid out with
    drop(
        state
            .reveal::<()>(700, Reveal::Start { margin: 0.0 })
            .expect("item 700 is in the list"),
    );
    window.show(&mut state, lines, None);
    window.show(&mut state, lines, None);
    let measured = state.measured_keys();
    assert!(measured.contains(&0) && measured.contains(&700));
    assert_eq!(high(&state, 700), 20.0);

    set_interface_size(InterfaceSize::Eighteen);
    window.show(&mut state, lines, None);
    let measured = state.measured_keys();
    assert!(measured.contains(&700), "in view, it is laid out again");
    assert_eq!(high(&state, 700), 24.0);
    assert!(
        !measured.contains(&0),
        "out of view, its extent at the old size is forgotten"
    );
    assert_eq!(
        high(&state, 0),
        LINE_ESTIMATE,
        "and it is the caller's estimate, not the old height"
    );
}

#[test]
fn a_disposable_measurement_commits_nothing() {
    let window = Window::new();
    let state = ListState::new();
    {
        let child = layout::scroll_child(
            |_| list(&state, 50, 1, true, |_| 80.0),
            Size::new(200.0, 300.0),
        );
        let _ = child.query(layout::Level::Preferred, &window.renderer);
        let _ = child.query_at(
            layout::Level::Preferred,
            &window.renderer,
            Size::new(240.0, 300.0),
        );
    }
    let counts = state.counts();
    assert_eq!(
        (counts.measured, counts.kept),
        (0, 0),
        "no heights measured, no place kept"
    );
    assert!(state.measured_keys().is_empty());
}

/// `count` buttons-like items along a horizontal list, item `i` `width(i)`
/// wide
fn row<'a>(
    state: &'a ListState<u64>,
    count: usize,
    width: impl Fn(usize) -> f32 + 'a,
) -> Element<'a, Message> {
    let spec = |i: usize| ItemSpec {
        key: i as u64,
        revision: 1,
        class: EstimateClass(0),
        gap: 8.0,
        shown: true,
        navigable: true,
    };
    scroll_list(state)
        .virtualised(true)
        .items(
            1,
            count,
            spec,
            |_| Estimate::Fixed { ems: 80.0 / 15.0 },
            |i| ListChild::new(widget::Space::new().width(width(i)).height(Length::Fill)),
        )
        .on_action(Message::List)
        .into()
}

#[test]
fn a_horizontal_list_builds_and_reveals_along_its_width() {
    let mut window = Window::new();
    let mut state = ListState::along(Axis::Horizontal);
    window.show(&mut state, |state| row(state, 500, |_| 80.0), None);
    window.show(&mut state, |state| row(state, 500, |_| 80.0), None);
    assert!(
        state.counts().built < 2 * 30,
        "about three widths of 600 px of items each time, not all 500: {}",
        state.counts().built
    );
    // 500 items of 80 with a gap of 8 before all but the first
    assert!(
        (state.content_extent() - (500.0 * 88.0 - 8.0)).abs() < 0.5,
        "the content is as wide as every item: {}",
        state.content_extent()
    );
    drop(
        state
            .reveal::<()>(400, Reveal::Start { margin: 0.0 })
            .expect("item 400"),
    );
    let mut look = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: None,
    };
    window.show(&mut state, |state| row(state, 500, |_| 80.0), None);
    window.show(
        &mut state,
        |state| row(state, 500, |_| 80.0),
        Some(&mut look),
    );
    assert!(state.measured_keys().contains(&400), "built once revealed");
    let start = state.start_of(400).unwrap();
    assert!(
        (state.view_start() - start).abs() < 1.0,
        "its start at the view's start: {} for {start}",
        state.view_start()
    );
}

fn row_id(i: usize) -> Id {
    Id::new(format!("row-{i}"))
}

/// `count` rows of 40 px, each a focusable button
fn rows<'a>(state: &'a ListState<u64>, count: usize, virtualised: bool) -> Element<'a, Message> {
    rows_navigable(state, count, virtualised, true)
}

fn rows_navigable<'a>(
    state: &'a ListState<u64>,
    count: usize,
    virtualised: bool,
    navigable: bool,
) -> Element<'a, Message> {
    let spec = move |i: usize| ItemSpec {
        key: i as u64,
        revision: 1,
        class: EstimateClass(0),
        gap: 0.0,
        shown: true,
        navigable,
    };
    scroll_list(state)
        .virtualised(virtualised)
        .items(
            1,
            count,
            spec,
            |_| Estimate::Fixed { ems: 40.0 / 15.0 },
            |i| {
                ListChild::new(
                    widget::button::custom(widget::Space::new().width(Length::Fill).height(40))
                        .id(row_id(i))
                        .on_press(Message::Pressed),
                )
            },
        )
        .on_action(Message::List)
        .into()
}

fn named(key: keyboard::key::Named, modifiers: keyboard::Modifiers) -> cosmic::iced::Event {
    cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(key),
        modified_key: keyboard::Key::Named(key),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

/// The id of the focused widget, if any
#[derive(Default)]
struct Focused(Option<Id>);

impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.0 = id.cloned();
        }
    }
}

fn focused(
    window: &mut Window,
    state: &mut ListState<u64>,
    count: usize,
    virtualised: bool,
) -> Option<Id> {
    let mut look = Focused::default();
    window.show(
        state,
        |state| rows(state, count, virtualised),
        Some(&mut look),
    );
    look.0
}

/// Focus row `i` as a click or Tab into it does
fn focus_row(
    window: &mut Window,
    state: &mut ListState<u64>,
    count: usize,
    virtualised: bool,
    i: usize,
) {
    let mut focus = operation::focusable::focus(row_id(i));
    window.show(
        state,
        |state| rows(state, count, virtualised),
        Some(&mut focus),
    );
    window.show(state, |state| rows(state, count, virtualised), None);
}

#[test]
fn arrow_keys_move_the_target_and_its_focus() {
    use keyboard::key::Named;
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 50, false), None);
    focus_row(&mut window, &mut state, 50, false, 3);
    assert_eq!(
        state.target(),
        Some(3),
        "focusing a row makes it the target"
    );
    let none = keyboard::Modifiers::default();
    let reported = window.send(
        &mut state,
        |state| rows(state, 50, false),
        None,
        &[named(Named::ArrowDown, none)],
    );
    assert!(reported.is_empty());
    assert_eq!(state.target(), Some(4));
    assert_eq!(
        focused(&mut window, &mut state, 50, false),
        Some(row_id(4)),
        "the focus follows the target"
    );
    focus_row(&mut window, &mut state, 50, false, 0);
    let reported = window.send(
        &mut state,
        |state| rows(state, 50, false),
        None,
        &[named(Named::ArrowUp, none)],
    );
    assert!(
        matches!(reported.as_slice(), [ListAction::PastStart]),
        "up from the first row: {reported:?}"
    );
    assert_eq!(state.target(), Some(0), "the list stays where it was");
    let reported = window.send(
        &mut state,
        |state| rows(state, 50, false),
        None,
        &[named(Named::Tab, none)],
    );
    assert!(
        matches!(reported.as_slice(), [ListAction::Leave { forward: true }]),
        "Tab leaves the list: {reported:?}"
    );
}

#[test]
fn end_reaches_a_row_not_built_and_focuses_it_once_built() {
    use keyboard::key::Named;
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 1000, true), None);
    focus_row(&mut window, &mut state, 1000, true, 0);
    assert!(
        !state.measured_keys().contains(&999),
        "the last row is not built"
    );
    let none = keyboard::Modifiers::default();
    drop(window.send(
        &mut state,
        |state| rows(state, 1000, true),
        None,
        &[named(Named::End, none)],
    ));
    assert_eq!(state.target(), Some(999));
    window.show(&mut state, |state| rows(state, 1000, true), None);
    assert_eq!(
        focused(&mut window, &mut state, 1000, true),
        Some(row_id(999)),
        "focused once built"
    );
    // A row is a button round 40 pixels, with 5 at each side: longer than
    // its estimate, and all of it is shown
    let end = state.start_of(999).unwrap() + 50.0;
    assert!(
        (state.view_start() + PAGE - end).abs() < 1.0,
        "the view ends with it: {} + {PAGE} for {end}; content {}, stands {:?}, measured {}",
        state.view_start(),
        state.content_extent(),
        state.stands(),
        state.measured_keys().len()
    );
}

#[test]
fn the_target_stays_built_and_focused_when_scrolled_away() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 1000, true), None);
    focus_row(&mut window, &mut state, 1000, true, 2);
    let mut away = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: Some(30_000.0),
    };
    window.show(&mut state, |state| rows(state, 1000, true), Some(&mut away));
    window.show(&mut state, |state| rows(state, 1000, true), None);
    assert!(
        state.view_start() > 20_000.0,
        "scrolled far away: {}",
        state.view_start()
    );
    assert_eq!(
        focused(&mut window, &mut state, 1000, true),
        Some(row_id(2)),
        "its focus survives"
    );
}

#[test]
fn a_list_without_targets_leaves_the_keys_to_its_items() {
    use keyboard::key::Named;
    let mut window = Window::new();
    let mut state = ListState::new();
    fn view(state: &ListState<u64>) -> Element<'_, Message> {
        rows_navigable(state, 20, false, false)
    }
    window.show(&mut state, view, None);
    let mut focus = operation::focusable::focus(row_id(3));
    window.show(&mut state, view, Some(&mut focus));
    let none = keyboard::Modifiers::default();
    let reported = window.send(
        &mut state,
        view,
        None,
        &[named(Named::Tab, none), named(Named::ArrowDown, none)],
    );
    assert!(reported.is_empty(), "nothing taken: {reported:?}");
    assert_eq!(state.target(), None, "no target in a list of none");
}

// Following the end. A list that follows its end stays there as its content
// and view change, in the layout where they change, whatever the order in
// which its scroll reports and tasks arrive. The harness drops every task
// `ListState::apply` returns, so nothing here can rely on one.

/// A wheel tick: `y` below zero scrolls down, `x` below zero to the right
fn wheel(x: f32, y: f32) -> cosmic::iced::Event {
    cosmic::iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x, y },
    })
}

fn along(axis: Axis, v: Vector) -> f32 {
    match axis {
        Axis::Vertical => v.y,
        Axis::Horizontal => v.x,
    }
}

fn extent(axis: Axis, size: Size) -> f32 {
    match axis {
        Axis::Vertical => size.height,
        Axis::Horizontal => size.width,
    }
}

/// Where the scrollable `id` stands along `axis` and where its end is,
/// after the layout it runs in; optionally moving it first, as the
/// scrollable operations do
struct Look {
    id: Id,
    axis: Axis,
    found: Option<(f32, f32)>,
    scroll_to: Option<f32>,
}

impl Look {
    fn at(state: &ListState<u64>) -> Self {
        Self {
            id: state.id().clone(),
            axis: state.axis(),
            found: None,
            scroll_to: None,
        }
    }

    fn scroll_to(state: &ListState<u64>, offset: f32) -> Self {
        Self {
            scroll_to: Some(offset),
            ..Self::at(state)
        }
    }

    /// The offset and the end it was found at
    fn stood(&self) -> (f32, f32) {
        self.found.expect("the list's scrollable")
    }
}

impl Operation for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id != Some(&self.id) {
            return;
        }
        let axis = self.axis;
        let end = (extent(axis, content.size()) - extent(axis, bounds.size())).max(0.0);
        self.found = Some((along(axis, translation), end));
        let main = |main: f32| match axis {
            Axis::Vertical => (None, Some(main)),
            Axis::Horizontal => (Some(main), None),
        };
        if let Some(offset) = self.scroll_to {
            let (x, y) = main(offset);
            state.scroll_to(AbsoluteOffset { x, y });
        }
    }
}

/// The list stands at its end and follows it
#[track_caller]
fn assert_pinned(state: &ListState<u64>, look: &Look, why: &str) {
    let (offset, end) = look.stood();
    assert!(
        (offset - end).abs() <= 1.0,
        "{why}: the view stands at {offset}, its end is at {end}"
    );
    assert!(state.follows_end(), "{why}: the list follows its end");
}

/// The list stands at `at` and does not follow its end
#[track_caller]
fn assert_stays(state: &ListState<u64>, look: &Look, at: f32, why: &str) {
    let (offset, end) = look.stood();
    assert!(
        (offset - at).abs() <= 1.0,
        "{why}: the view stands at {offset}, not {at} (end {end})"
    );
    assert!(
        !state.follows_end(),
        "{why}: the list does not follow its end"
    );
}

/// `count` items of 50 px a gap of 10 apart behind a leading line of 24:
/// 50 of them are 3024 px, so the end of a view `PAGE` tall is at 2524
fn convo(state: &ListState<u64>, count: usize) -> Element<'_, Message> {
    list(state, count, 1, false, |_| 50.0)
}

/// A list that follows its end, laid out with `count` items and standing
/// there
fn following(window: &mut Window, count: usize) -> ListState<u64> {
    let mut state = ListState::following_end();
    window.show(&mut state, |state| convo(state, count), None);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, count), Some(&mut look));
    assert_pinned(&state, &look, "to begin with");
    state
}

#[test]
fn a_wheel_tick_at_the_end_then_growth_stays_at_the_new_end() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    // The tick unpins the scrollable to an absolute offset at its end, and
    // reports a user scroll there; whatever task that returns never runs
    drop(window.send(
        &mut state,
        |state| convo(state, 50),
        None,
        &[wheel(0.0, -50.0)],
    ));
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_pinned(&state, &look, "ten items arrived");
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 70), Some(&mut look));
    assert_pinned(&state, &look, "and ten more");
}

#[test]
fn a_wheel_tick_at_the_end_then_a_shorter_view_stays_at_the_end() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    drop(window.send(
        &mut state,
        |state| convo(state, 50),
        None,
        &[wheel(0.0, -50.0)],
    ));
    // Something below the list, a composer, took 100 px of its view
    window.size.height = PAGE - 100.0;
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 50), Some(&mut look));
    assert_pinned(&state, &look, "the view got shorter");
}

#[test]
fn a_wheel_tick_at_the_end_then_shrinking_stays_at_the_end() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    drop(window.send(
        &mut state,
        |state| convo(state, 50),
        None,
        &[wheel(0.0, -50.0)],
    ));
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 40), Some(&mut look));
    assert_pinned(&state, &look, "ten items went");
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 50), Some(&mut look));
    assert_pinned(&state, &look, "and came back");
}

#[test]
fn a_move_to_the_middle_is_kept_as_items_arrive() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    // What ListState::scroll_to does, and then the operation its task runs
    drop(state.scroll_to::<()>(1000.0));
    let mut to = Look::scroll_to(&state, 1000.0);
    window.show(&mut state, |state| convo(state, 50), Some(&mut to));
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 1000.0, "ten items arrived below the view");
    let place = state.place().expect("a place once moved");
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 70), Some(&mut look));
    assert_stays(&state, &look, 1000.0, "and ten more");
    assert_eq!(
        state.place(),
        Some(place),
        "the same item at the view's start"
    );
}

#[test]
fn a_raw_move_to_the_middle_while_following_stops_following() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    // The operation alone, the list's state not told
    let mut to = Look::scroll_to(&state, 1000.0);
    window.show(&mut state, |state| convo(state, 50), Some(&mut to));
    assert!(
        !state.follows_end(),
        "a move away from the end, not by the user"
    );
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 1000.0, "ten items arrived below the view");
}

#[test]
fn a_wheel_tick_up_is_not_undone_by_a_layout_that_still_follows() {
    let mut window = Window::new();
    let mut state = following(&mut window, 50);
    let end = 24.0 + 50.0 * 60.0 - PAGE;
    // The tick's report is not applied yet, so the next view is built from
    // a state that still follows, as the runtime may build it
    let reports = window.messages(&state, |state| convo(state, 50), None, &[wheel(0.0, 50.0)]);
    assert!(state.follows_end(), "not told of the tick yet");
    let mut look = Look::at(&state);
    let later = window.messages(&state, |state| convo(state, 60), Some(&mut look), &[]);
    let (offset, _) = look.stood();
    assert!(
        (offset - (end - 50.0)).abs() <= 1.0,
        "the view stays 50 px up from where its end was: {offset}"
    );
    for message in reports.into_iter().chain(later) {
        if let Message::List(action) = message {
            drop(state.apply::<()>(action));
        }
    }
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 70), Some(&mut look));
    assert_stays(&state, &look, end - 50.0, "once told of the tick");
}

/// A list at 2100, not following: a page forward from there (450) passes
/// the end at 2524
fn reading_at_2100(window: &mut Window) -> ListState<u64> {
    let mut state = ListState::new();
    window.show(&mut state, |state| convo(state, 50), None);
    let mut to = Look::scroll_to(&state, 2100.0);
    window.show(&mut state, |state| convo(state, 50), Some(&mut to));
    window.show(&mut state, |state| convo(state, 50), None);
    assert!(!state.follows_end());
    state
}

#[test]
fn a_page_forward_to_the_end_follows_it_through_growth() {
    let mut window = Window::new();
    let mut state = reading_at_2100(&mut window);
    let task = state.scroll_pages::<()>(1.0);
    assert_eq!(
        window.run(&mut state, |state| convo(state, 50), task),
        1,
        "one operation"
    );
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_pinned(&state, &look, "paged to the end, then ten items arrived");
}

/// The runtime lays the view out again before it runs the page's
/// operation: output that arrives with the key is laid out first
#[test]
fn a_page_forward_to_the_end_follows_output_laid_out_before_its_scroll() {
    let mut window = Window::new();
    let mut state = reading_at_2100(&mut window);
    let task = state.scroll_pages::<()>(1.0);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 2100.0, "ten items laid out before the page");
    window.run(&mut state, |state| convo(state, 60), task);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_pinned(&state, &look, "then the page reached the scrollable");
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 70), Some(&mut look));
    assert_pinned(&state, &look, "and ten more items arrived");
}

/// A page whose operation never runs leaves the list as it was, restored
/// where it stood in a new widget tree (a tab switched away and back)
#[test]
fn a_lost_page_forward_changes_nothing() {
    let mut window = Window::new();
    let mut state = reading_at_2100(&mut window);
    drop(state.scroll_pages::<()>(1.0));
    assert!(
        !state.follows_end(),
        "not following before the page arrives"
    );
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 2100.0, "ten items arrived");
    let mut elsewhere = Window::new();
    let mut look = Look::at(&state);
    elsewhere.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 2100.0, "restored in a new widget tree");
}

/// A scroll up between the key and its operation is not undone: the page
/// then scrolls by a page from there, short of the end
#[test]
fn a_page_forward_after_a_scroll_up_scrolls_by_a_page() {
    let mut window = Window::new();
    let mut state = reading_at_2100(&mut window);
    let task = state.scroll_pages::<()>(1.0);
    drop(window.send(
        &mut state,
        |state| convo(state, 50),
        None,
        &[wheel(0.0, 50.0)],
    ));
    window.run(&mut state, |state| convo(state, 50), task);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 2050.0 + 450.0, "a page on from 2050");
}

#[test]
fn two_queued_pages_reach_and_follow_the_end() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| convo(state, 50), None);
    let mut to = Look::scroll_to(&state, 1800.0);
    window.show(&mut state, |state| convo(state, 50), Some(&mut to));
    window.show(&mut state, |state| convo(state, 50), None);
    // Both are requested at 1800, where one 450 px page falls short of 2524.
    let first = state.scroll_pages::<()>(1.0);
    let second = state.scroll_pages::<()>(1.0);
    assert_eq!(window.run(&mut state, |state| convo(state, 50), first), 1);
    assert_eq!(window.run(&mut state, |state| convo(state, 50), second), 1);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 50), Some(&mut look));
    assert_pinned(&state, &look, "the second queued page reached the end");
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_pinned(&state, &look, "then ten items arrived");
}

#[test]
fn a_page_forward_short_of_the_end_does_not_follow_it() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| convo(state, 50), None);
    let mut to = Look::scroll_to(&state, 1000.0);
    window.show(&mut state, |state| convo(state, 50), Some(&mut to));
    window.show(&mut state, |state| convo(state, 50), None);
    let task = state.scroll_pages::<()>(1.0);
    assert!(!state.follows_end(), "1450 is short of the end at 2524");
    window.run(&mut state, |state| convo(state, 50), task);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 60), Some(&mut look));
    assert_stays(&state, &look, 1450.0, "ten items arrived below the view");
}

#[test]
fn only_a_move_away_from_the_end_stops_following() {
    let mut window = Window::new();
    let mut state = reading_at_2100(&mut window);
    // Asked to follow the end again: it follows from now on, though the
    // snap has not reached the scrollable yet
    let task = state.follow_end::<()>();
    assert!(state.follows_end());
    // Items arrive first: the layout reports new content under the same
    // offset, which is not a move
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 51), Some(&mut look));
    assert!(
        (look.stood().0 - 2100.0).abs() <= 1.0,
        "the offset is unchanged: {:?}",
        look.stood()
    );
    assert!(
        state.follows_end(),
        "a layout alone does not stop following"
    );
    window.run(&mut state, |state| convo(state, 51), task);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| convo(state, 51), Some(&mut look));
    assert_pinned(&state, &look, "once the snap arrived");
    // A move away from the end, not by the user, does
    let mut to = Look::scroll_to(&state, 1000.0);
    window.show(&mut state, |state| convo(state, 51), Some(&mut to));
    assert!(!state.follows_end(), "moved away from the end");
}

/// Items 50.25 px tall: the content is 3036.5 px, and its end at 2536.5
/// is between whole pixels, where the scrollable's offset is rounded
fn fractional(state: &ListState<u64>) -> Element<'_, Message> {
    list(state, 50, 2, false, |_| 50.25)
}

#[test]
fn a_wheel_tick_up_of_less_than_a_pixel_is_not_undone_by_a_layout_that_still_follows() {
    let mut window = Window::new();
    let mut state = ListState::following_end();
    window.show(&mut state, fractional, None);
    let mut look = Look::at(&state);
    window.show(&mut state, fractional, Some(&mut look));
    assert_pinned(&state, &look, "to begin with");
    // 0.8 px up: rounded, the offset still looks as if at the end
    let reports = window.messages(&state, fractional, None, &[wheel(0.0, 0.8)]);
    let later = window.messages(&state, fractional, None, &[]);
    for message in reports.into_iter().chain(later) {
        if let Message::List(action) = message {
            drop(state.apply::<()>(action));
        }
    }
    let mut look = Look::at(&state);
    window.show(&mut state, fractional, Some(&mut look));
    let (offset, end) = look.stood();
    assert!(!state.follows_end(), "scrolled up, by however little");
    assert!(offset < end, "not pinned again: {offset} of {end}");
}
#[test]
fn a_horizontal_list_follows_its_end_along_its_width() {
    let mut window = Window::new();
    let mut state = ListState::along(Axis::Horizontal);
    drop(state.follow_end::<()>());
    window.show(&mut state, |state| row(state, 50, |_| 80.0), None);
    let mut look = Look::at(&state);
    window.show(
        &mut state,
        |state| row(state, 50, |_| 80.0),
        Some(&mut look),
    );
    assert_pinned(&state, &look, "to begin with");
    drop(window.send(
        &mut state,
        |state| row(state, 50, |_| 80.0),
        None,
        &[wheel(-50.0, 0.0)],
    ));
    let mut look = Look::at(&state);
    window.show(
        &mut state,
        |state| row(state, 60, |_| 80.0),
        Some(&mut look),
    );
    assert_pinned(&state, &look, "a tick at the end, then ten items arrived");
    // A move to the middle is kept
    drop(state.scroll_to::<()>(1000.0));
    let mut to = Look::scroll_to(&state, 1000.0);
    window.show(&mut state, |state| row(state, 60, |_| 80.0), Some(&mut to));
    let mut look = Look::at(&state);
    window.show(
        &mut state,
        |state| row(state, 70, |_| 80.0),
        Some(&mut look),
    );
    assert_stays(&state, &look, 1000.0, "ten items arrived past the view");
}

#[test]
fn a_virtualised_list_follows_its_end_as_new_items_are_measured() {
    let mut window = Window::new();
    let mut state = ListState::following_end();
    // Items from 200 on are 120 px, not the 50 their estimate says
    fn view(state: &ListState<u64>, count: usize) -> Element<'_, Message> {
        list(
            state,
            count,
            2,
            true,
            |i| if i >= 200 { 120.0 } else { 50.0 },
        )
    }
    window.show(&mut state, |state| view(state, 200), None);
    let mut look = Look::at(&state);
    window.show(&mut state, |state| view(state, 200), Some(&mut look));
    assert_pinned(&state, &look, "to begin with");
    drop(window.send(
        &mut state,
        |state| view(state, 200),
        None,
        &[wheel(0.0, -50.0)],
    ));
    let mut look = Look::at(&state);
    window.show(&mut state, |state| view(state, 210), Some(&mut look));
    assert_pinned(&state, &look, "ten taller items arrived");
    assert!(
        state.measured_keys().contains(&209),
        "the last item is built and measured"
    );
    let exact = 24.0 + 200.0 * 60.0 + 10.0 * 130.0;
    assert!(
        (state.content_extent() - exact).abs() < 0.5,
        "its exact extent counts: {}",
        state.content_extent()
    );
}

// What an application's code may do while the list is built and laid out.

/// Everything a list says of itself, read as an application may
fn read(state: &ListState<u64>) -> f32 {
    let _ = (state.target(), state.place(), state.place_at(10.0));
    let _ = (state.window(), state.on_screen(0), state.stands());
    let _ = (state.index_of(0), state.start_of(0), state.any_shown());
    let _ = (state.measured_keys(), state.counts(), state.page_extent());
    let _ = state.keys_given_twice();
    state.view_start() + state.content_extent()
}

/// How often each piece of an application's code read the list's state
static READS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
const READERS: [&str; 8] = [
    "an item's spec",
    "an item's estimate",
    "a child being made",
    "a child being laid out",
    "the content being placed",
    "an operation on a child",
    "an event given to a child",
    "an action being reported",
];

/// A child whose widget reads the list's state whenever it is called
struct Reading<'a, F> {
    child: Element<'a, Message>,
    read_by: F,
}

impl<F: Fn(usize)> Widget<Message, cosmic::Theme, Renderer> for Reading<'_, F> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        (self.read_by)(3);
        let child = self.child.as_widget_mut();
        let node = child.layout(&mut tree.children[0], renderer, limits);
        Node::with_children(node.size(), vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        (self.read_by)(5);
        let layout = layout.children().next().expect("the child's");
        let child = self.child.as_widget_mut();
        child.operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &cosmic::iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn clipboard::Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        (self.read_by)(6);
        let layout = layout.children().next().expect("the child's");
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &cosmic::Theme,
        _: &Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

/// A list whose closures, and whose children's widgets, read its state
fn read_throughout(state: &ListState<u64>) -> Element<'_, Message> {
    let read_by = move |reader: usize| {
        assert!(read(state) >= 0.0);
        READS[reader].fetch_add(1, Ordering::Relaxed);
    };
    scroll_list(state)
        .virtualised(true)
        .items(
            1,
            100,
            |i| {
                read_by(0);
                ItemSpec {
                    key: i as u64,
                    revision: 1,
                    class: EstimateClass(0),
                    gap: 0.0,
                    shown: true,
                    navigable: true,
                }
            },
            |_| {
                read_by(1);
                Estimate::Fixed { ems: 2.0 }
            },
            |i| {
                read_by(2);
                let space = widget::Space::new().width(Length::Fill).height(40);
                let child = widget::button::custom(space).id(row_id(i)).into();
                ListChild::new(Element::new(Reading { child, read_by }))
            },
        )
        .map_content(move |content| {
            read_by(4);
            content
        })
        .on_action(move |action| {
            read_by(7);
            Message::List(action)
        })
        .into()
}

/// An application's code runs while nothing of the list's is borrowed: the
/// closures it gives, and its items' own widgets
#[test]
fn a_closure_and_a_child_may_read_the_lists_state() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, read_throughout, None);
    let mut focus = operation::focusable::focus(row_id(0));
    window.show(&mut state, read_throughout, Some(&mut focus));
    // A redraw reports where the view stands; these keys report the rest
    let none = keyboard::Modifiers::default();
    let keys = [keyboard::key::Named::ArrowUp, keyboard::key::Named::Tab];
    let keys = keys.map(|key| named(key, none));
    let reported = window.send(&mut state, read_throughout, None, &keys);
    assert!(
        matches!(
            reported[..],
            [ListAction::PastStart, ListAction::Leave { forward: true }]
        ),
        "{reported:?}"
    );
    for (reader, reads) in READERS.iter().zip(&READS) {
        assert!(reads.load(Ordering::Relaxed) > 0, "{reader} read it");
    }
}

/// `count` rows of 40 px, none a target; row 2 is a text box holding `text`
fn with_a_text_box<'a>(
    state: &'a ListState<u64>,
    count: usize,
    text: &str,
) -> Element<'a, Message> {
    scroll_list(state)
        .virtualised(true)
        .items(
            1,
            count,
            |i| ItemSpec {
                key: i as u64,
                revision: 1,
                class: EstimateClass(0),
                gap: 0.0,
                shown: true,
                navigable: false,
            },
            |_| Estimate::Fixed { ems: 40.0 / 15.0 },
            |i| {
                if i == 2 {
                    let field = cosmic::iced::widget::text_input("", text)
                        .id(row_id(2))
                        .on_input(Message::Typed);
                    ListChild::new(widget::container(field).height(40))
                } else {
                    ListChild::new(widget::Space::new().width(Length::Fill).height(40))
                }
            },
        )
        .on_action(Message::List)
        .into()
}

/// The text the box `id` holds in its own state
struct Held(Id, Option<String>);

impl Operation for Held {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text_input(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::TextInput) {
        if id == Some(&self.0) {
            self.1 = Some(state.text().to_owned());
        }
    }
}

/// A text box being typed in keeps its state when it is scrolled out of
/// what a virtualised list builds, though it is no target of the arrow keys
#[test]
fn a_focused_text_box_keeps_its_text_out_of_the_window() {
    use keyboard::key::Named;
    let none = keyboard::Modifiers::default();
    let typed = |c: &str| {
        let mut event = named(Named::Enter, none);
        if let cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            text,
            ..
        }) = &mut event
        {
            *key = keyboard::Key::Character(c.into());
            *modified_key = key.clone();
            *text = Some(c.into());
        }
        event
    };
    // An event sent, and the text the box then has
    let send = |window: &mut Window, state: &mut ListState<u64>, text: &mut String, event| {
        let now = text.clone();
        let events = [event];
        for message in window.messages(
            state,
            |state| with_a_text_box(state, 1000, &now),
            None,
            &events,
        ) {
            match message {
                Message::List(action) => drop(state.apply::<()>(action)),
                Message::Typed(new) => *text = new,
                Message::Pressed => {}
            }
        }
    };
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut text = String::new();
    let mut focus = operation::focusable::focus(row_id(2));
    window.show(
        &mut state,
        |state| with_a_text_box(state, 1000, ""),
        Some(&mut focus),
    );
    for event in [typed("a"), typed("b"), named(Named::ArrowLeft, none)] {
        send(&mut window, &mut state, &mut text, event);
    }
    assert_eq!(text, "ab", "typed into the box");

    let mut away = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: Some(30_000.0),
    };
    let operation: Option<&mut dyn Operation> = Some(&mut away);
    window.show(
        &mut state,
        |state| with_a_text_box(state, 1000, "ab"),
        operation,
    );
    assert!(state.view_start() > 20_000.0, "{}", state.view_start());

    let mut look = Focused::default();
    window.show(
        &mut state,
        |state| with_a_text_box(state, 1000, "ab"),
        Some(&mut look),
    );
    assert_eq!(look.0, Some(row_id(2)), "it still has the focus");
    let mut held = Held(row_id(2), None);
    window.show(
        &mut state,
        |state| with_a_text_box(state, 1000, "ab"),
        Some(&mut held),
    );
    assert_eq!(held.1.as_deref(), Some("ab"), "and its text");
    send(&mut window, &mut state, &mut text, typed("X"));
    assert_eq!(text, "aXb", "and its caret, between the two letters");

    // At the cost of one item
    let before = state.counts().built;
    window.show(&mut state, |state| with_a_text_box(state, 1000, "ab"), None);
    let built = state.counts().built - before;
    assert_eq!(
        built,
        state.window().len() as u64 + 1,
        "one item more is built"
    );
}

/// Where the view of `state` stands, after a layout of [`list`]
fn stands_in(window: &mut Window, state: &mut ListState<u64>, count: usize) -> f32 {
    let mut look = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: None,
    };
    window.show(
        state,
        |state| list(state, count, count as u64, true, |_| 50.0),
        Some(&mut look),
    );
    look.y.expect("the scrollable")
}

/// An application may ask for an item before the list was built: the first
/// build decides, and its layout goes there
#[test]
fn a_reveal_asked_before_the_first_build_is_kept() {
    // At a place of its own, in the very first layout
    let mut window = Window::new();
    let mut state = ListState::new();
    let asked = state.reveal::<()>(700, Reveal::Start { margin: 16.0 });
    drop(asked.expect("kept: the list cannot tell yet whether it has the item"));
    let y = stands_in(&mut window, &mut state, 1000);
    assert!(state.measured_keys().contains(&700), "built at once");
    let start = state.start_of(700).unwrap();
    assert!((y - (start - 16.0)).abs() < 1.0, "{y} for {start}");
    let y = stands_in(&mut window, &mut state, 1000);
    let start = state.start_of(700).unwrap();
    assert!(
        (y - (start - 16.0)).abs() < 1.0,
        "and it stays: {y} for {start}"
    );

    // Just into view: by the view's own extent, known at that layout
    let mut window = Window::new();
    let mut state = ListState::new();
    drop(state.reveal::<()>(11, Reveal::Nearest).expect("kept"));
    let y = stands_in(&mut window, &mut state, 1000);
    let end = state.start_of(11).unwrap() + 50.0;
    assert!(end > PAGE, "below the first page: {end}");
    assert!((y + PAGE - end).abs() < 1.0, "the view ends with it: {y}");

    // Once built, the list can tell
    assert!(state.reveal::<()>(5000, Reveal::Nearest).is_none());
    assert!(state.target_key::<()>(5000).is_none());
}

/// A jump is decided by the build that follows it. Where that has not got
/// the item the jump is over, and is not made when the item comes
#[test]
fn a_jump_is_over_when_the_next_build_has_not_its_item() {
    let mut window = Window::new();
    let mut state = ListState::new();
    drop(state.reveal::<()>(700, Reveal::Nearest).expect("taken"));
    assert_eq!(stands_in(&mut window, &mut state, 0), 0.0);
    assert_eq!(stands_in(&mut window, &mut state, 1000), 0.0, "never built");

    // Nor on a list laid out, where the item goes before the build
    drop(
        state
            .reveal::<()>(700, Reveal::Nearest)
            .expect("it is there"),
    );
    assert_eq!(stands_in(&mut window, &mut state, 20), 0.0);
    assert_eq!(stands_in(&mut window, &mut state, 1000), 0.0, "laid out");
}

/// Any other move asked for, or made by the reader, before the build takes
/// the place of a jump
#[test]
fn a_jump_is_ended_by_any_other_move() {
    type Move = (&'static str, fn(&mut ListState<u64>));
    let moves: [Move; 6] = [
        ("the end followed", |state| drop(state.follow_end::<()>())),
        ("its start shown", |state| state.show_start()),
        ("scrolled", |state| drop(state.scroll_to::<()>(0.0))),
        ("scrolled a part of the way", |state| {
            drop(state.scroll_to_fraction::<()>(0.0))
        }),
        ("a page back", |state| drop(state.scroll_pages::<()>(-1.0))),
        ("its items forgotten", |state| state.clear()),
    ];
    for (why, move_away) in moves {
        let mut window = Window::new();
        let mut state = ListState::new();
        stands_in(&mut window, &mut state, 1000);
        drop(state.reveal::<()>(700, Reveal::Nearest).expect("there"));
        move_away(&mut state);
        assert_eq!(stands_in(&mut window, &mut state, 1000), 0.0, "{why}");
        assert_eq!(stands_in(&mut window, &mut state, 1000), 0.0, "{why}");
    }

    // The reader's scroll, which the application hears of after it asked
    let mut window = Window::new();
    let mut state = ListState::new();
    stands_in(&mut window, &mut state, 1000);
    let wheel = [cosmic::iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -30.0 },
    })];
    let messages = window.messages(
        &state,
        |state| list(state, 1000, 1000, true, |_| 50.0),
        None,
        &wheel,
    );
    drop(state.reveal::<()>(700, Reveal::Nearest).expect("there"));
    for message in messages {
        if let Message::List(action) = message {
            drop(state.apply::<()>(action));
        }
    }
    let y = stands_in(&mut window, &mut state, 1000);
    assert!((1.0..200.0).contains(&y), "the reader's: {y}");
}

/// Of two jumps asked for before one layout the second is made
#[test]
fn a_jump_takes_the_place_of_one_that_waits() {
    let mut window = Window::new();
    let mut state = ListState::new();
    stands_in(&mut window, &mut state, 1000);
    let start = Reveal::Start { margin: 0.0 };
    drop(state.reveal::<()>(700, start).expect("there"));
    drop(state.reveal::<()>(300, start).expect("there"));
    for _ in 0..2 {
        let y = stands_in(&mut window, &mut state, 1000);
        assert_eq!(Some(y), state.start_of(300));
    }
}

/// A jump asked of a list on no screen, as in a tab that is not shown, is
/// made when it is shown again, whatever is laid out meanwhile
#[test]
fn a_jump_waits_for_a_hidden_list_to_be_shown() {
    let mut window = Window::new();
    let mut state = ListState::new();
    stands_in(&mut window, &mut state, 1000);
    let mut other = ListState::new();
    stands_in(&mut window, &mut other, 50);
    let start = Reveal::Start { margin: 0.0 };
    drop(state.reveal::<()>(700, start).expect("there"));
    assert_eq!(stands_in(&mut window, &mut other, 50), 0.0, "the other's");
    for _ in 0..2 {
        let y = stands_in(&mut window, &mut state, 1000);
        assert_eq!(Some(y), state.start_of(700));
    }
}

/// A list that follows its end does so until a jump is made, not until one
/// is asked for
#[test]
fn a_list_follows_its_end_until_a_jump_is_made() {
    let mut window = Window::new();
    let mut state = ListState::following_end();
    drop(state.reveal::<()>(5000, Reveal::Nearest).expect("taken"));
    assert!(state.follows_end(), "asked for");
    stands_in(&mut window, &mut state, 100);
    assert!(state.follows_end(), "and not made");
    let y = stands_in(&mut window, &mut state, 110);
    assert!(
        (y + PAGE - state.content_extent()).abs() < 1.0,
        "at the end"
    );

    drop(
        state
            .reveal::<()>(40, Reveal::Start { margin: 0.0 })
            .unwrap(),
    );
    assert!(state.follows_end(), "asked for");
    let y = stands_in(&mut window, &mut state, 110);
    assert_eq!(y, state.start_of(40).unwrap());
    assert!(!state.follows_end(), "and made");
    assert_eq!(stands_in(&mut window, &mut state, 120), y, "it stays there");
}

/// A jump that finds the view as far along as it can go does not move it:
/// it is over, and the list follows its end as before, however much comes
/// next
#[test]
fn a_jump_that_cannot_move_the_view_leaves_the_list_following() {
    for reveal in [Reveal::Start { margin: 0.0 }, Reveal::Nearest] {
        for growth in [&[111, 150][..], &[150]] {
            let mut window = Window::new();
            let mut state = ListState::following_end();
            stands_in(&mut window, &mut state, 110);
            drop(state.reveal::<()>(108, reveal).expect("there"));
            // The jump's own layout, and those after it
            for count in std::iter::once(&110).chain(growth) {
                let y = stands_in(&mut window, &mut state, *count);
                let end = state.content_extent() - PAGE;
                let why = format!("{reveal:?}, {count} of {growth:?}");
                assert!((y - end).abs() < 1.0, "{why}: at {y}, its end {end}");
                assert!(state.follows_end(), "{why}");
            }
        }
    }
}

/// An item longer than it was estimated to be is shown to its end: the jump
/// is made when it has been laid out. Until then the list says where the
/// jump is expected to lead
#[test]
fn a_reveal_shows_the_end_of_an_item_longer_than_its_estimate() {
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut rows = hundreds(0..60);
    rows[40].1 = 300.0;
    view_of(&mut window, &mut state, 1, &rows, None);
    drop(state.reveal::<()>(40, Reveal::Nearest).expect("there"));
    assert_eq!(state.view_start(), 4100.0 - PAGE, "by its estimate of 100");
    assert_eq!(
        view_of(&mut window, &mut state, 1, &rows, None),
        4300.0 - PAGE
    );
    assert_eq!(state.view_start(), 4300.0 - PAGE);
    // In view already: nothing moves
    drop(state.reveal::<()>(39, Reveal::Nearest).expect("there"));
    assert_eq!(
        view_of(&mut window, &mut state, 1, &rows, None),
        4300.0 - PAGE
    );
}

/// The keyboard can be given to a list that was built and not laid out yet,
/// or to one of its items
#[test]
fn the_keyboard_given_before_the_first_layout_is_kept() {
    for enter in [true, false] {
        let mut window = Window::new();
        let mut state = ListState::new();
        drop(rows(&state, 1000, true));
        let asked: Option<Task<()>> = if enter {
            state.enter(false)
        } else {
            state.target_key(999)
        };
        drop(asked.expect("taken"));
        window.show(&mut state, |state| rows(state, 1000, true), None);
        assert_eq!(state.target(), Some(999));
        assert_eq!(
            focused(&mut window, &mut state, 1000, true),
            Some(row_id(999)),
            "focused once built"
        );
        // A row is a button round 40 pixels, with 5 at each side
        let end = state.start_of(999).unwrap() + 50.0;
        let start = state.view_start();
        assert!(
            (start + PAGE - end).abs() < 1.0,
            "the view ends with it: {start} for {end}"
        );
    }
}

/// The keyboard sent to a row that is gone before it is built goes nowhere:
/// not to the row that is the target in its place, which nobody asked for
/// and which may be out of view
#[test]
fn the_keyboard_sent_to_a_row_that_goes_is_given_to_no_other() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 1000, true), None);
    drop(state.target_key::<()>(900).expect("there"));
    window.show(&mut state, |state| rows(state, 20, true), None);
    assert_eq!(state.target(), Some(19), "the target is another's");
    assert_eq!(focused(&mut window, &mut state, 20, true), None);
    assert_eq!(state.view_start(), 0.0);
}

/// The same by a key: the row that had the focus keeps it
#[test]
fn a_key_to_a_row_that_goes_leaves_the_focus_where_it_was() {
    use keyboard::key::Named;
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 1000, true), None);
    focus_row(&mut window, &mut state, 1000, true, 0);
    let end = [named(Named::End, keyboard::Modifiers::default())];
    drop(window.send(&mut state, |state| rows(state, 1000, true), None, &end));
    assert_eq!(state.target(), Some(999));
    window.show(&mut state, |state| rows(state, 20, true), None);
    let holder = focused(&mut window, &mut state, 20, true);
    assert_eq!(holder, Some(row_id(0)));
}

/// Another move asked for before the keyboard arrives takes the place of
/// all of that jump, the focus it was to give too
#[test]
fn a_move_asked_for_after_the_keyboard_was_sent_ends_that() {
    let mut window = Window::new();
    let mut state = ListState::new();
    window.show(&mut state, |state| rows(state, 1000, true), None);
    drop(state.enter::<()>(false).expect("there"));
    drop(state.scroll_to::<()>(0.0));
    window.show(&mut state, |state| rows(state, 1000, true), None);
    assert_eq!(focused(&mut window, &mut state, 1000, true), None);
    assert_eq!(state.view_start(), 0.0);
}

/// A list never built is on no screen, as a search's results before there is
/// a query: it does not take the keyboard, nor when its items come
#[test]
fn a_list_never_built_does_not_take_the_keyboard() {
    let mut window = Window::new();
    let mut state = ListState::new();
    assert!(state.enter::<()>(true).is_none());
    assert!(state.target_key::<()>(3).is_none());
    window.show(&mut state, |state| rows(state, 20, true), None);
    assert_eq!(state.target(), None);
    assert_eq!(focused(&mut window, &mut state, 20, true), None);
}

/// What a screen reader is told of a list: the items it builds
#[cfg(feature = "a11y")]
#[test]
fn the_lists_items_are_in_the_accessibility_tree() {
    use cosmic::iced::advanced::Layout;
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree;
    let window = Window::new();
    let state = ListState::new();
    let mut list = rows(&state, 3, false);
    let mut held = Tree::new(list.as_widget());
    list.as_widget_mut().diff(&mut held);
    let limits = Limits::new(Size::ZERO, window.size);
    let node = list
        .as_widget_mut()
        .layout(&mut held, &window.renderer, &limits);
    let tree = list
        .as_widget()
        .a11y_nodes(Layout::new(&node), &held, mouse::Cursor::Unavailable);
    let nodes = || tree.root().iter().chain(tree.children());
    for i in 0..3 {
        let id = iced_accessibility::A11yId::from(row_id(i));
        let found = nodes().find(|node| *node.id() == id);
        let node = found.unwrap_or_else(|| panic!("no node for row {i}"));
        let bounds = node.node().bounds().expect("where it is");
        assert_eq!(
            (bounds.y0, bounds.y1),
            (50.0 * i as f64, 50.0 * (i + 1) as f64),
            "where row {i} is"
        );
    }
}

/// The rows `items`, each its key and how long it is, at list revision
/// `revision`. The rows are looked up as an application looks up its own:
/// asking for one that is not there panics
fn sized<'a>(
    state: &'a ListState<u64>,
    revision: u64,
    items: &[(u64, f32)],
) -> Element<'a, Message> {
    let items: Rc<[(u64, f32)]> = items.into();
    let told = items.clone();
    scroll_list(state)
        .virtualised(true)
        .items(
            revision,
            items.len(),
            move |i| ItemSpec {
                key: told[i].0,
                revision: told[i].1 as u64,
                class: EstimateClass(0),
                gap: 0.0,
                shown: true,
                navigable: false,
            },
            |_| Estimate::Fixed { ems: 100.0 / 15.0 },
            move |i| ListChild::new(widget::Space::new().width(Length::Fill).height(items[i].1)),
        )
        .on_action(Message::List)
        .into()
}

/// Rows of 100 pixels with the keys `keys`
fn hundreds(keys: impl IntoIterator<Item = u64>) -> Vec<(u64, f32)> {
    keys.into_iter().map(|key| (key, 100.0)).collect()
}

/// The list's items changed whenever its revision or their number did,
/// whatever the two numbers are: an application that counts its revisions
/// up by one gives a next revision and a number of rows that differ in the
/// same bits
#[test]
fn a_row_removed_at_the_next_revision_is_noticed() {
    let mut window = Window::new();
    let mut state = ListState::new();
    let (all, fewer) = (hundreds(0..61), hundreds((0..61).filter(|&key| key != 30)));
    window.show(&mut state, |state| sized(state, 2, &all), None);
    // At the end, where the last row is built
    let mut look = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to: Some(5600.0),
    };
    window.show(&mut state, |state| sized(state, 2, &all), Some(&mut look));
    window.show(&mut state, |state| sized(state, 3, &fewer), None);
    assert_eq!(state.index_of(30), None, "it is gone");
    assert_eq!(state.index_of(60), Some(59));
    assert!((state.content_extent() - 6000.0).abs() < 0.5);
    // And one added
    window.show(&mut state, |state| sized(state, 4, &all[..60]), None);
    window.show(&mut state, |state| sized(state, 5, &all), None);
    assert_eq!(state.index_of(60), Some(60), "it is there");
}

/// Lay `items` out at list revision `revision` and say where the view
/// stands then; `scroll_to` scrolls it after that, and the list is told
fn view_of(
    window: &mut Window,
    state: &mut ListState<u64>,
    revision: u64,
    items: &[(u64, f32)],
    scroll_to: Option<f32>,
) -> f32 {
    let mut look = Offset {
        id: state.id().clone(),
        y: None,
        scroll_to,
    };
    window.show(
        state,
        |state| sized(state, revision, items),
        Some(&mut look),
    );
    look.y.expect("the scrollable")
}

/// The reader scrolls, and items change before the list is laid out again:
/// the place is what the reader scrolled to, among the items as they were
#[test]
fn a_scroll_and_a_change_before_one_layout_keep_the_place() {
    // Three rows of 100 arrive above
    let mut window = Window::new();
    let mut state = ListState::new();
    let rows = hundreds(0..60);
    view_of(&mut window, &mut state, 1, &rows, Some(1050.0));
    view_of(&mut window, &mut state, 1, &rows, Some(1070.0));
    let more = hundreds((1000..1003).chain(0..60));
    let y = view_of(&mut window, &mut state, 2, &more, None);
    assert_eq!(y, 1370.0, "the rows above moved it down by 300");

    // The item being read grows from 600 to 800
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut rows = hundreds(0..60);
    rows[10].1 = 600.0;
    view_of(&mut window, &mut state, 1, &rows, Some(1300.0));
    view_of(&mut window, &mut state, 1, &rows, Some(1310.0));
    rows[10].1 = 800.0;
    let y = view_of(&mut window, &mut state, 2, &rows, None);
    assert_eq!(y, 1310.0, "it grew below what is being read");
}

/// The reader is 300 pixels into an item of 600 when it grows by 200. An
/// item laid out keeps them as many pixels into it as they were, so what
/// grows after what they read moves nothing
#[test]
fn an_item_growing_below_the_views_start_moves_nothing() {
    let mut before = hundreds(0..60);
    before[10].1 = 600.0;
    let mut after = before.clone();
    after[10].1 = 800.0;
    let mut window = Window::new();
    let mut state = ListState::new();
    view_of(&mut window, &mut state, 1, &before, Some(1300.0));
    view_of(&mut window, &mut state, 1, &before, None);
    // The known limit: the list is told how long an item is, and not where
    // in it something changed. Had the 200 gone before what is being read,
    // the view would stand here too, 200 from it. That ends when rows are
    // items of their own
    let y = view_of(&mut window, &mut state, 2, &after, None);
    assert_eq!(y, 1300.0);

    // Text streaming in at the end, by 20 a line, the reader scrolled up
    // to 300 into that reply
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut rows = hundreds(0..11);
    rows[10].1 = 1000.0;
    view_of(&mut window, &mut state, 1, &rows, Some(1300.0));
    for line in 1..=50 {
        rows[10].1 += 20.0;
        let y = view_of(&mut window, &mut state, 1 + line, &rows, None);
        assert_eq!(y, 1300.0, "at line {line}");
    }
    // The same, reading an earlier item
    view_of(&mut window, &mut state, 51, &rows, Some(450.0));
    for line in 51..=60 {
        rows[10].1 += 20.0;
        let y = view_of(&mut window, &mut state, 1 + line, &rows, None);
        assert_eq!(y, 450.0, "at line {line}");
    }
}

/// While an item's new content is still being prepared, a stand-in is
/// built and the item is as long as it is estimated to be. The reader is
/// not placed by that: once the content is there they are where they were
#[test]
fn a_stand_in_does_not_lose_the_place() {
    // Item 1 of 3 rows, as long as `reply`, or prepared still
    fn rows(state: &ListState<u64>, revision: u64, reply: Option<f32>) -> Element<'_, Message> {
        let spec = move |i: usize| ItemSpec {
            key: i as u64,
            revision: if i == 1 { revision } else { 0 },
            class: EstimateClass(i as u8),
            gap: 0.0,
            shown: true,
            navigable: false,
        };
        let row = |height: f32| widget::Space::new().width(Length::Fill).height(height);
        scroll_list(state)
            .virtualised(true)
            .items(
                revision,
                3,
                spec,
                // Shorter than it is
                |_| Estimate::Content {
                    summary: ContentSummary {
                        segments: vec![Segment::Fixed(10.0)],
                        indent: 0.0,
                    },
                    around: 0.0,
                },
                move |i| match (i, reply) {
                    (1, Some(height)) => ListChild::new(row(height)),
                    (1, None) => ListChild::provisional(row(30.0)),
                    _ => ListChild::new(row(800.0)),
                },
            )
            .on_action(Message::List)
            .into()
    }
    // Before and after the end of its estimate
    for into in [100.0, 1900.0] {
        let mut window = Window::new();
        let mut state = ListState::new();
        // Where the view stands, and where item 1 ends
        let mut at = |revision, reply, scroll_to| {
            let mut look = Offset {
                id: state.id().clone(),
                y: None,
                scroll_to,
            };
            window.show(
                &mut state,
                |state| rows(state, revision, reply),
                Some(&mut look),
            );
            let end = state.start_of(2).expect("the item after it");
            (look.y.expect("the scrollable"), end)
        };
        at(1, Some(2000.0), Some(800.0 + into));
        assert_eq!(at(1, Some(2000.0), None), (800.0 + into, 2800.0));
        // Meanwhile the item is as long as estimated, some 200. A reader
        // further into it than that does see the view move: to the item's
        // end, the next one coming up from below, and back afterwards
        for _ in 0..2 {
            let (y, end) = at(2, None, None);
            assert!(end > 900.0 && end < 2700.0, "between the two: {end}");
            let stands = if into == 100.0 { 900.0 } else { end };
            assert_eq!(y, stands);
        }
        assert_eq!(at(3, Some(2020.0), None), (800.0 + into, 2820.0));
    }
}

/// An application that gives one key to two items is told of it, and
/// nothing is lost or moved by it: the second is an item of its own, and
/// the key means the first
#[test]
fn a_key_given_twice_is_said_and_moves_nothing() {
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut rows = hundreds(0..60);
    view_of(&mut window, &mut state, 1, &rows, None);
    assert_eq!(state.keys_given_twice(), [0; 0], "all is well");
    // Items 13 and 40 are given the key of item 10, the 40th twice as long
    rows[13].0 = 10;
    rows[40] = (10, 200.0);
    view_of(&mut window, &mut state, 2, &rows, Some(1050.0));
    assert_eq!(state.keys_given_twice(), [10], "named once");
    for _ in 0..3 {
        let y = view_of(&mut window, &mut state, 2, &rows, None);
        assert_eq!(y, 1050.0, "reading the first");
    }
    rows[16].1 = 150.0;
    let y = view_of(&mut window, &mut state, 3, &rows, None);
    assert_eq!(y, 1050.0, "and an item between them grew");
    let built = state.measured_keys();
    assert_eq!(
        built.iter().filter(|&&key| key == 10).count(),
        2,
        "the two in the window are both built"
    );
    assert_eq!(state.index_of(10), Some(10), "the key is the first's");
    assert_eq!(state.start_of(10), Some(1000.0));

    // The others keep the reader too, each at its own extent
    view_of(&mut window, &mut state, 3, &rows, Some(4050.0));
    for start in [1350.0, 4200.0] {
        view_of(&mut window, &mut state, 3, &rows, Some(start));
        for _ in 0..3 {
            let y = view_of(&mut window, &mut state, 3, &rows, None);
            assert_eq!(y, start);
        }
    }
    // Rows arrive above
    let mut more = hundreds(1000..1003);
    more.extend(&rows);
    let y = view_of(&mut window, &mut state, 4, &more, None);
    assert_eq!(y, 4500.0, "the third is where it was in the view");
    assert_eq!(state.keys_given_twice(), [10]);
    // Put right
    view_of(&mut window, &mut state, 5, &hundreds(0..60), None);
    assert_eq!(state.keys_given_twice(), [0; 0]);

    // Each is asked its own estimate, once: a new second one is not taken
    // for the first, though its revision is the same
    let state = ListState::new();
    let asked = |revision: u64, keys: &[u64]| {
        let asked = RefCell::new(Vec::new());
        drop(scroll_list::<u64, Message>(&state).virtualised(true).items(
            revision,
            keys.len(),
            |i| ItemSpec {
                key: keys[i],
                revision: 1,
                class: EstimateClass(0),
                gap: 0.0,
                shown: true,
                navigable: false,
            },
            |i| {
                asked.borrow_mut().push(i);
                Estimate::Fixed { ems: 2.0 }
            },
            |_| ListChild::new(widget::Space::new()),
        ));
        asked.into_inner()
    };
    assert_eq!(asked(1, &[10, 11]), [0, 1]);
    assert_eq!(asked(2, &[10, 11, 10]), [2], "the new one alone");
    assert_eq!(asked(3, &[11, 10, 10]), [0; 0], "all three are known");
    assert_eq!(asked(4, &[10, 10, 10, 11]), [2], "a third, before another");
}

/// Items under one key each keep their own widgets' state, the focus here,
/// and the arrow keys go on from the one that has it
#[test]
fn items_under_one_key_keep_their_own_state_and_the_keyboard() {
    /// Rows, each its key and the number of its button
    fn buttons<'a>(
        state: &'a ListState<u64>,
        revision: u64,
        rows: &'static [(u64, usize)],
    ) -> Element<'a, Message> {
        scroll_list(state)
            .items(
                revision,
                rows.len(),
                |i| ItemSpec {
                    key: rows[i].0,
                    revision: 0,
                    class: EstimateClass(0),
                    gap: 0.0,
                    shown: true,
                    navigable: true,
                },
                |_| Estimate::Fixed { ems: 3.0 },
                |i| {
                    let button = widget::button::custom(widget::Space::new().height(40));
                    ListChild::new(button.id(row_id(rows[i].1)).on_press(Message::Pressed))
                },
            )
            .on_action(Message::List)
            .into()
    }
    const ROWS: &[(u64, usize)] = &[(1, 0), (7, 1), (2, 2), (7, 3), (3, 4)];
    let press = |key| [named(key, keyboard::Modifiers::empty())];
    let mut window = Window::new();
    let mut state = ListState::new();
    let mut focused = |rows, revision, focus: Option<usize>, key| {
        window.show(&mut state, |state| buttons(state, revision, rows), None);
        if let Some(row) = focus {
            let mut focus = operation::focusable::focus::<()>(row_id(row));
            window.show(
                &mut state,
                |state| buttons(state, revision, rows),
                Some(&mut focus),
            );
        }
        if let Some(key) = key {
            window.send(
                &mut state,
                |state| buttons(state, revision, rows),
                None,
                &press(key),
            );
        }
        let mut look = Focused::default();
        window.show(
            &mut state,
            |state| buttons(state, revision, rows),
            Some(&mut look),
        );
        (look.0, state.target())
    };
    // From the second 7 to the row after it, and back
    let down = focused(ROWS, 1, Some(3), Some(keyboard::key::Named::ArrowDown));
    assert_eq!(down, (Some(row_id(4)), Some(3)));
    let up = focused(ROWS, 1, None, Some(keyboard::key::Named::ArrowUp));
    assert_eq!(up, (Some(row_id(3)), Some(7)));
    // The row above them goes: the focus stays with the second
    let moved = focused(&ROWS[1..], 2, None, None);
    assert_eq!(moved, (Some(row_id(3)), Some(7)));
}

/// One state given to two lists of the same view is a mistake that costs no
/// more than what it shows: the items the first list was built from are gone
/// when it is laid out, since the second told the state its own
#[test]
fn one_state_shown_by_two_lists_does_not_panic() {
    let mut window = Window::new();
    let mut state = ListState::new();
    for _ in 0..2 {
        window.show(
            &mut state,
            |state| {
                let lists = [20, 3].map(|count| list(state, count, 1, true, |_| 50.0));
                widget::Column::with_children(lists).into()
            },
            None,
        );
    }
}
