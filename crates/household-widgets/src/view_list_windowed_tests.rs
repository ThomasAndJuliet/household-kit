// SPDX-License-Identifier: GPL-3.0-only

//! A list with rows in a view that is mounted as an application's is. What it
//! shows is compared with the same list of items, which is whole, wherever that can be.

use super::part_tests::block;
use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::layout::{Limits, Node};
use cosmic::iced::advanced::renderer::Style;
use cosmic::iced::advanced::widget::operation::{Focusable, Scrollable, focusable};
use cosmic::iced::advanced::widget::{Id, Operation, Tree as WidgetTree, operation::Outcome};
use cosmic::iced::advanced::{Layout, Widget};
use cosmic::iced::futures::executor;
use cosmic::iced::runtime;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Event, Length, Point, Rectangle, Task, event, keyboard, mouse, window};
use cosmic::widget;
use imbl::Vector;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

#[path = "view_list_bench.rs"]
mod bench;
#[path = "view_list_menus_tests.rs"]
mod menus;
#[cfg(feature = "a11y")]
#[path = "view_list_told_tests.rs"]
mod told;

#[expect(
    clippy::disallowed_methods,
    reason = "the rule of measures, not the rule of texts: a measure is made here, for these tests"
)]
const TREES: Measure = Measure::named("TREES", 400.0);
#[expect(
    clippy::disallowed_methods,
    reason = "the rule of measures, not the rule of texts: a measure is made here, for these tests"
)]
const LEAST: Measure = Measure::named("LEAST", 200.0);

const ROOM: Size = Size::new(500.0, 500.0);

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Trees(ListAction),
    Typed,
}

/// A control, which is found by the name it has for its id.
#[derive(Clone, Value)]
struct TextBox(String);

impl<'a> Leaf<'a, Message> for TextBox {
    fn view(&self, _: Level) -> Element<'a, Message> {
        text_box(self.0.clone())
    }
}

thread_local! {
    /// How many times something went through the controls of a list's items.
    static VISITS: Cell<usize> = const { Cell::new(0) };
}

/// Draws nothing, and counts in [`VISITS`] each operation that goes through it.
#[derive(Clone, Copy, Value)]
struct Counted;

impl<'a> Leaf<'a, Message> for Counted {
    fn view(&self, _: Level) -> Element<'a, Message> {
        Element::new(Self)
    }
}

impl Widget<Message, cosmic::Theme, cosmic::Renderer> for Counted {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut WidgetTree, _: &cosmic::Renderer, _: &Limits) -> Node {
        Node::new(Size::new(1.0, 1.0))
    }
    fn draw(
        &self,
        _: &WidgetTree,
        _: &mut cosmic::Renderer,
        _: &cosmic::Theme,
        _: &Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    fn operate(
        &mut self,
        _: &mut WidgetTree,
        _: Layout<'_>,
        _: &cosmic::Renderer,
        _: &mut dyn Operation,
    ) {
        VISITS.set(VISITS.get() + 1);
    }
}

fn text_box<'a>(name: String) -> Element<'a, Message> {
    cosmic::iced::widget::text_input("", "abc")
        .id(Id::new(name))
        .on_input(|_| Message::Typed)
        .width(120)
        .into()
}

#[derive(Clone)]
struct Tree {
    name: String,
    /// How wide and how high a block it has.
    size: (f32, f32),
    /// How many words it has, which take more lines in a narrower room.
    words: usize,
    /// Over its block, so the control's top is the tree's.
    has_a_control: bool,
    /// Its control is under its block.
    is_under: bool,
    hidden: bool,
}

/// Trees in woods, between two controls that are not the list's.
struct App {
    state: ListState,
    woods: Vec<Vector<Tree>>,
    /// Whether the trees are given as rows, or else as items.
    windowed: bool,
    /// The list is a page's, with its title in the scroller.
    is_a_page: bool,
    /// The list is in two columns, the second from the second wood on.
    is_in_two: bool,
    /// Which of the two controls beside the list there are.
    beside: Vec<&'static str>,
    /// The list is far to the right in a page that scrolls across.
    is_far_across: bool,
    /// How many trees' parts were made.
    made: Rc<Cell<usize>>,
}

impl App {
    /// `count` trees in woods of `wood` each, `size` large.
    fn new(count: usize, wood: usize, size: impl Fn(usize) -> (f32, f32)) -> Self {
        let trees: Vec<_> = (0..count)
            .map(|at| Tree {
                name: format!("tree-{at}"),
                size: size(at),
                words: 0,
                has_a_control: false,
                is_under: false,
                hidden: false,
            })
            .collect();
        Self {
            state: ListState::new(),
            woods: trees.chunks(wood).map(Vector::from).collect(),
            windowed: true,
            is_a_page: false,
            is_in_two: false,
            beside: vec!["before", "after"],
            is_far_across: false,
            made: Rc::default(),
        }
    }

    fn trees(&mut self) -> impl Iterator<Item = &mut Tree> {
        self.woods.iter_mut().flatten()
    }

    fn view(&self) -> View<'_, Message> {
        let list = list(&self.state, Message::Trees);
        let list = list.groups(self.woods.iter().enumerate().map(|(at, trees)| {
            let made = self.made.clone();
            let part = move |tree: &Tree| {
                made.set(made.get() + 1);
                let (width, height) = tree.size;
                let words = (tree.words > 0).then(|| Label::new("pine ".repeat(tree.words)).into());
                let control = tree.has_a_control.then(|| {
                    let counted = Counted.into_part();
                    column(
                        Kind::GroupRelated,
                        [TextBox(tree.name.clone()).into(), counted],
                    )
                });
                let block = block(width, height).into();
                let parts = if tree.is_under {
                    [Some(block), words, control]
                } else {
                    [control, Some(block), words]
                };
                column(Kind::GroupRelated, parts.into_iter().flatten())
            };
            let wood = Group::new(Kind::SettingsSection, format!("wood-{at}"))
                .heading(Label::new(format!("Wood {at}")))
                .framed(Kind::SettingsCard, "card");
            if self.windowed {
                let rows = Rows::of(trees, |tree| tree.name.clone());
                wood.rows(rows.shown_by(&(), |(), tree| !tree.hidden), part)
            } else {
                wood.items_where(trees, |tree| tree.name.clone(), |tree| !tree.hidden, part)
            }
        }));
        let width = ColumnWidth::between(LEAST, TREES);
        let last = [] as [Part<'_, Message>; 0];
        if self.is_a_page {
            let page = list.in_a_page(width, |columns| {
                let title = Label::new("Every tree").named("title");
                column(Kind::Page, [title, columns])
            });
            return stages(last, page.named("trees"));
        }
        let trees = if self.is_in_two {
            list.in_two_columns("wood-1", width)
        } else {
            list.in_one_column(width)
        };
        let trees = trees.grows().named("trees");
        let control = |name: &str| {
            let is_there = self.beside.contains(&name);
            is_there.then(|| TextBox(name.to_owned()).into_part())
        };
        if self.is_far_across {
            let far = block(1000.0, 20.0).into_part();
            let parts = [control("before"), Some(far), Some(trees)];
            let page = sideways(row(Kind::GroupSeparate, parts.into_iter().flatten()));
            return stages(last, page);
        }
        let parts = [control("before"), Some(trees), control("after")];
        stages(
            last,
            column(Kind::GroupSeparate, parts.into_iter().flatten()),
        )
    }
}

/// Reads the list's scroller and the control that has the focus, and first
/// scrolls the one and gives a control the other.
#[derive(Default)]
struct Look {
    scroll_to: Option<f32>,
    focus: Option<Id>,
    top: f32,
    /// How far across the page round the list is scrolled.
    across: f32,
    bounds: Rectangle,
    focused: Option<String>,
    /// The control to look for, and its box.
    find: Option<Id>,
    found: Option<Rectangle>,
    /// The tops of the controls of the trees.
    trees: Vec<f32>,
}

impl Operation for Look {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        at: cosmic::iced::Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some(y) = self.scroll_to {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
        (self.top, self.bounds) = (at.y, bounds);
        self.across += at.x;
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if self.find.is_some() && self.find.as_ref() == id {
            self.found = Some(bounds);
        }
        if id.is_some_and(|id| id.to_string().contains("tree-")) {
            self.trees.push(bounds.y);
        }
        if self.focus.is_some() {
            if self.focus.as_ref() == id {
                state.focus();
            } else {
                state.unfocus();
            }
        }
        if state.is_focused() {
            self.focused = id.map(ToString::to_string);
        }
    }
}

type Ui<'a> = UserInterface<'a, Message, cosmic::Theme, cosmic::Renderer>;

struct Window {
    app: App,
    id: window::Id,
    room: Size,
    pointer: Point,
    /// The view is in a dialog of the toolkit's, over a control of the window's.
    in_a_dialog: bool,
    renderer: cosmic::Renderer,
    cache: Option<Cache>,
}

impl Window {
    fn new(app: App) -> Self {
        Self::shown(app, false)
    }

    fn shown(app: App, in_a_dialog: bool) -> Self {
        let mut window = Self {
            app,
            id: window::Id::unique(),
            room: ROOM,
            pointer: Point::new(ROOM.width / 2.0, ROOM.height / 2.0),
            in_a_dialog,
            renderer: renderer(),
            cache: None,
        };
        window.settle();
        window
    }

    fn with_ui<T>(&mut self, run: impl FnOnce(&mut Ui<'_>, &mut cosmic::Renderer) -> T) -> T {
        let cache = self.cache.take().unwrap_or_default();
        let mut view: Element<'_, Message> = self.app.view().into();
        if self.in_a_dialog {
            let dialog = widget::container(view)
                .width(self.room.width)
                .height(self.room.height);
            let under = widget::container(text_box("under".into()))
                .width(Length::Fill)
                .height(Length::Fill);
            view = widget::popover(under)
                .modal(true)
                .position(widget::popover::Position::Point(Point::ORIGIN))
                .popup(dialog)
                .into();
        }
        let mut ui = UserInterface::build(view, self.room, cache, &mut self.renderer);
        let out = run(&mut ui, &mut self.renderer);
        self.cache = Some(ui.into_cache());
        out
    }

    /// Give a view that is built anew `event`, and say what it sent and whether
    /// it kept the event for itself. What it sent is taken in, and the tasks that
    /// gives are run.
    fn send(&mut self, event: Event) -> (usize, event::Status) {
        let at = self.pointer;
        let (sent, status) = self.with_ui(|ui, renderer| {
            let mut sent = Vec::new();
            let (_, status) = ui.update(
                &[event],
                mouse::Cursor::Available(at),
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut sent,
            );
            (sent, status)
        });
        let count = sent.len();
        for message in sent {
            if let Message::Trees(action) = message {
                let task = self.app.state.update(action);
                run(&mut [&mut *self], task);
            }
        }
        (
            count,
            status.first().copied().unwrap_or(event::Status::Ignored),
        )
    }

    fn frame(&mut self) -> usize {
        let drawn = window::Event::RedrawRequested(Instant::now());
        self.send(Event::Window(drawn)).0
    }

    /// Draw the window until the view has nothing more to say, and say how many
    /// frames that took.
    fn settle(&mut self) -> usize {
        for frames in 1..200 {
            if self.frame() == 0 {
                return frames;
            }
        }
        panic!("a view that is drawn goes on sending");
    }

    fn look(&mut self, mut look: Look) -> Look {
        self.with_ui(|ui, renderer| ui.operate(renderer, &mut look));
        look
    }

    fn top(&mut self) -> f32 {
        self.look(Look::default()).top
    }

    fn focused(&mut self) -> Option<String> {
        self.look(Look::default()).focused
    }

    fn focus(&mut self, name: &str) {
        self.look(Look {
            focus: Some(Id::new(name.to_owned())),
            ..Look::default()
        });
        self.settle();
        assert_eq!(self.focused().as_deref(), Some(name));
    }

    /// Go to the tree `name` and give its control the focus.
    fn focus_far(&mut self, name: &str) {
        self.go_to(name);
        self.focus(name);
    }

    fn scroll_to(&mut self, top: f32) {
        self.look(Look {
            scroll_to: Some(top),
            ..Look::default()
        });
        self.settle();
    }

    /// In the view as it stands, and in one layout of it, the trees' controls follow
    /// one another with no more than `most` between their tops.
    fn assert_controls_follow(&mut self, most: f32) {
        let look = self.look(Look::default());
        let view = look.bounds.y..look.bounds.y + look.bounds.height;
        let tops = look.trees.iter().map(|top| top - look.top);
        let mut at = view.start;
        for top in tops.filter(|top| view.contains(top)) {
            assert!(top - at <= most, "blank from {at} to {top}");
            at = top;
        }
        assert!(view.end - at <= most, "blank from {at} to {}", view.end);
    }

    fn wheel(&mut self, down: f32) {
        self.send(Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -down },
        }));
        self.settle();
    }

    fn go_to(&mut self, name: &str) {
        self.app.state.reveal(name.to_owned(), Reveal::Start);
        self.settle();
    }

    /// Where on the window the control `name` is seen, whether in view or not.
    fn control(&mut self, name: &str) -> Rectangle {
        let look = self.look(Look {
            find: Some(Id::new(name.to_owned())),
            ..Look::default()
        });
        let there = look.found.expect("the control is built");
        let is_in_the_list = name.starts_with("tree-");
        let scrolled = if is_in_the_list { look.top } else { 0.0 };
        Rectangle {
            y: there.y - scrolled,
            ..there
        }
    }

    /// All of the control `name` of a tree is seen. Where the list moved from
    /// `before` to show it, so is all of its tree, if the view is high enough.
    fn assert_seen(&mut self, name: &str, before: f32) {
        let control = self.control(name);
        let look = self.look(Look::default());
        let view = look.bounds;
        let is_seen =
            |y: f32, height: f32| y >= view.y - 1.0 && y + height <= view.y + view.height + 1.0;
        assert!(
            is_seen(control.y, control.height),
            "{name}'s control: {control:?}"
        );
        let tree = self.tree(name);
        if look.top != before && tree.height <= view.height {
            let y = tree.y + view.y - look.top;
            assert!(is_seen(y, tree.height), "{name}: {tree:?}");
        }
    }

    /// The box of the tree `name`, down from the top of what the list scrolls.
    fn tree(&self, name: &str) -> Rectangle {
        let ends = format!("/{name}");
        let boxes = self.boxes();
        let tree = boxes.iter().find(|(path, _)| path.ends_with(&ends));
        tree.expect("the tree is built").1
    }

    /// Press the control `name` with the pointer where it is seen, near its top or
    /// its foot.
    fn press(&mut self, name: &str, near_its_top: bool) {
        let control = self.control(name);
        let down = if near_its_top {
            3.0
        } else {
            control.height - 3.0
        };
        self.pointer = Point::new(control.center_x(), control.y + down);
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            self.send(Event::Mouse(event));
        }
        self.settle();
        assert_eq!(self.focused().as_deref(), Some(name), "it was pressed");
    }

    /// Type a letter.
    fn type_a_letter(&mut self) {
        let key = keyboard::Key::Character("b".into());
        self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            modifiers: keyboard::Modifiers::empty(),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyB),
            location: keyboard::Location::Standard,
            text: Some("b".into()),
            repeat: false,
        }));
        self.settle();
    }

    /// The key Tab goes down, and nothing is drawn yet. The answer is whether a widget
    /// kept it for itself.
    fn tab_key(&mut self, forward: bool) -> event::Status {
        let key = keyboard::Key::Named(keyboard::key::Named::Tab);
        let modifiers = if forward {
            keyboard::Modifiers::empty()
        } else {
            keyboard::Modifiers::SHIFT
        };
        self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            modifiers,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Tab),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
        }))
        .1
    }

    /// Press Tab as a person does: where no widget keeps it for itself, the
    /// application's window goes on to the next control.
    fn tab(&mut self, forward: bool) -> Option<String> {
        let status = self.tab_key(forward);
        if status == event::Status::Ignored {
            let step: Box<dyn Operation> = if forward {
                Box::new(focusable::focus_next())
            } else {
                Box::new(focusable::focus_previous())
            };
            operate(&mut [&mut *self], step);
        }
        self.settle();
        self.focused()
    }

    /// Every named part's box, down from the top of what the list scrolls.
    fn boxes(&self) -> Vec<(String, Rectangle)> {
        let shown = self.app.view().shown(&self.renderer, self.room);
        let boxes = shown.boxes();
        let scroller = boxes.iter().find(|(path, _)| path == "trees");
        let top = scroller.expect("the list is shown").1.y;
        let down = |(path, bounds): (String, Rectangle)| {
            let bounds = Rectangle {
                y: bounds.y - top,
                ..bounds
            };
            (path, bounds)
        };
        boxes.into_iter().map(down).collect()
    }

    /// The numbers of the trees that are built, each with its box.
    fn built(&self) -> Vec<(usize, Rectangle)> {
        let number = |path: &str| path.rsplit('/').next()?.strip_prefix("tree-")?.parse().ok();
        let boxes = self.boxes().into_iter();
        boxes
            .filter_map(|(path, bounds)| Some((number(&path)?, bounds)))
            .collect()
    }

    /// How far below the top of the view the tree `name` begins, which has a
    /// control. Both are read in one layout of one view: another view can take
    /// what is left out to be of another length.
    fn seen(&mut self, name: &str) -> f32 {
        let look = self.look(Look {
            find: Some(Id::new(name.to_owned())),
            ..Look::default()
        });
        look.found.expect("the tree is built").y - look.bounds.y - look.top
    }

    /// Nothing that the reader sees is left out: the trees in the view follow
    /// one another, with no more between them than a heading has.
    fn assert_no_blank(&mut self, what: &str) {
        // How far it is scrolled is read in one view and the boxes in the next, which
        // can take what is left out to be of another length. Once two views running
        // have the same trees and begin at the same height nothing more is found out,
        // and the two agree. That height is not the same to the pixel: a length is
        // rounded by where it stands, so far down by a few hundredths of a pixel, and
        // more than a thousand trees are taken to be as long as the mean of those.
        let mut read = || {
            let look = self.look(Look::default());
            (look.top, look.bounds.height, self.built())
        };
        let names = |built: &[(usize, Rectangle)]| -> Vec<_> {
            built.iter().map(|(number, _)| *number).collect()
        };
        let mut before = read();
        let mut tops = vec![before.0];
        let (top, height, built) = loop {
            let now = read();
            tops.push(now.0);
            if (now.0 - before.0).abs() < 8.0 && names(&now.2) == names(&before.2) {
                break now;
            }
            assert!(tops.len() < 20, "{what}: no two views agree: {tops:?}");
            before = now;
        };
        let end = top + height;
        let mut at = top;
        for (_, tree) in built {
            if tree.y + tree.height > top && tree.y < end {
                assert!(tree.y - at < 90.0, "{what}: blank from {at} to {}", tree.y);
                at = tree.y + tree.height;
            }
        }
        assert!(end - at < 90.0, "{what}: blank from {at} to {end}");
    }
}

/// Run `operation`, and those it leads to, over every window of an application,
/// as the runtime does.
fn operate(windows: &mut [&mut Window], mut operation: Box<dyn Operation>) {
    loop {
        for window in windows.iter_mut() {
            operation.set_window_id(window.id);
            window.with_ui(|ui, renderer| ui.operate(renderer, &mut *operation));
        }
        match operation.finish() {
            Outcome::Chain(next) => operation = next,
            Outcome::None | Outcome::Some(()) => break,
        }
    }
}

/// Run `task`, in which there are operations alone, in an application that has
/// these windows.
fn run(windows: &mut [&mut Window], task: Task<Message>) {
    let actions = runtime::task::into_stream(task).into_iter();
    for action in actions.flat_map(executor::block_on_stream) {
        let runtime::Action::Widget(operation) = action else {
            panic!("a list's task does something else: {action:?}");
        };
        operate(windows, operation);
    }
}

/// Numbers that look like chance and are the same every time.
fn numbers(seed: u32) -> impl FnMut(u32) -> u32 {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    move |below| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state % below
    }
}

// Once every tree was laid out, what is built of a windowed list stands where
// the whole list has it: every box, and how far the scroller is, over lists of
// all shapes with hidden trees and woods.
#[test]
fn a_windowed_list_has_the_boxes_of_the_whole_one() {
    for seed in 1..=25 {
        let mut chance = numbers(seed);
        let count = 40 + chance(80) as usize;
        let sizes: Vec<_> = (0..count)
            .map(|_| (100.0 + chance(90) as f32, 5.3 + chance(120) as f32 * 0.7))
            .collect();
        let hidden: Vec<_> = (0..count).map(|_| chance(4) == 0).collect();
        let wood = 1 + chance(30) as usize;
        let app = |windowed| {
            let mut app = App::new(count, wood, |at| sizes[at]);
            for (tree, hidden) in app.trees().zip(&hidden) {
                tree.hidden = *hidden;
                tree.words = 1;
            }
            app.windowed = windowed;
            app.is_a_page = seed % 3 == 0;
            app
        };
        let (mut window, mut whole) = (Window::new(app(true)), Window::new(app(false)));
        for at in 0..count {
            window.go_to(&format!("tree-{at}"));
        }
        for _ in 0..12 {
            let at = chance(count as u32) as usize;
            if hidden[at] {
                continue;
            }
            let to = format!("tree-{at}");
            window.go_to(&to);
            whole.go_to(&to);
            assert!(
                (window.top() - whole.top()).abs() <= 1.0,
                "seed {seed}, {to}"
            );
            let (some, all) = (window.boxes(), whole.boxes());
            assert!(some.len() < all.len(), "seed {seed}: all is built");
            for (path, bounds) in some {
                let (_, there) = all
                    .iter()
                    .find(|(other, _)| *other == path)
                    .expect("the whole list has the part");
                let far = [
                    bounds.x - there.x,
                    bounds.y - there.y,
                    bounds.width - there.width,
                    bounds.height - there.height,
                ];
                assert!(
                    far.iter().all(|by| by.abs() < 0.1),
                    "seed {seed}, {to}, {path}: {bounds:?} and not {there:?}"
                );
            }
        }
    }
}

// Ten thousand trees, of which a view makes some 40 at the top and 60 in the
// middle: the list is some 400 high, a tree 20, and as much as is seen is made
// again on each side that has any.
#[test]
fn a_long_list_makes_only_its_windows_parts() {
    let mut window = Window::new(App::new(10_000, 100, |_| (100.0, 20.0)));
    let mut made = |to: &str| {
        window.go_to(to);
        window.app.made.set(0);
        window.frame();
        let made = window.app.made.get();
        window.assert_no_blank(to);
        made
    };
    let found = ["tree-0", "tree-5050", "tree-9999"].map(&mut made);
    println!("made of 10000: {found:?}");
    assert!(
        found.iter().all(|made| (20..=60).contains(made)),
        "{found:?}"
    );
}

// Trees are 100 to 195 wide, each with a word. Wherever the list is scrolled to,
// its column and every card in it have one width and one place.
#[test]
fn scrolling_changes_no_width() {
    let mut app = App::new(900, 30, |at| (100.0 + (at % 57) as f32 * 1.7, 30.0));
    app.trees().for_each(|tree| tree.words = 1);
    let mut window = Window::new(app);
    for room in [ROOM, Size::new(300.0, 500.0)] {
        window.room = room;
        for part in ["/column-1", "/card"] {
            let mut widths = Vec::new();
            for to in [0.0, 900.0, 7000.0, 19_000.0, 1.0e6, 40.0] {
                window.scroll_to(to);
                let boxes = window.boxes().into_iter();
                let its = boxes.filter(|(path, _)| path.ends_with(part));
                widths.extend(its.map(|(_, bounds)| (bounds.x, bounds.width)));
            }
            assert!(!widths.is_empty());
            widths.dedup();
            assert_eq!(widths.len(), 1, "{part} in {room:?}");
        }
    }
}

// The scroller is dragged far into what is not built, and moved a little at a
// time: there is never a blank once the view has settled.
#[test]
fn what_is_scrolled_to_is_built() {
    let app = App::new(3000, 40, |at| {
        (100.0, if at % 400 < 200 { 15.0 } else { 130.0 })
    });
    let mut window = Window::new(with_all_controls(app));
    window.assert_no_blank("the first view");
    for to in [20_000.0, 90_000.0, 1.0e7, 50_000.0, 3000.0, 0.0] {
        window.scroll_to(to);
        // A block, a control and a heading are no more than that together.
        window.assert_controls_follow(290.0);
        window.assert_no_blank("dragged");
    }
    for _ in 0..60 {
        window.wheel(170.0);
        window.assert_no_blank("by the wheel");
    }
}

// Far down a long list, among trees of odd lengths most of which were never laid out,
// the view is drawn again and again with nothing changed. The list does not creep.
#[test]
fn a_view_that_changes_nothing_moves_nothing() {
    let app = App::new(3000, 40, |at| (100.0, 10.3 + (at * 37 % 90) as f32 * 0.7));
    let mut window = Window::new(with_all_controls(app));
    for to in [30_000.0, 100_000.0, 61_234.0] {
        window.scroll_to(to);
        let top = window.top();
        for _ in 0..10 {
            window.frame();
            assert_eq!(window.top(), top, "scrolled to {to}");
        }
    }
}

// The list is ordered by what is newest, and the tree at the top of the view goes to the
// front of it, or to the end. The reader sees the others where they were.
#[test]
fn a_tree_that_moves_does_not_take_the_reader_along() {
    for mut window in both(|| with_all_controls(App::new(300, 300, |_| (100.0, 40.0)))) {
        for (top, to) in [(150, 0), (200, 299)] {
            window.go_to(&format!("tree-{top}"));
            let next = format!("tree-{}", top + 2);
            let before = window.seen(&next);
            assert!((1.0..ROOM.height).contains(&before), "{next}: {before}");
            let trees = &mut window.app.woods[0];
            let name = format!("tree-{top}");
            let at = trees.iter().position(|tree| tree.name == name);
            let tree = trees.remove(at.expect("it is in the wood"));
            trees.insert(to, tree);
            window.settle();
            let after = window.seen(&next);
            assert!((after - before).abs() <= 1.0, "{next}: {before}, {after}");
            window.assert_no_blank(&next);
        }
    }
}

// The trees at the end are far longer than those that were laid out, or shorter.
// The scroller is let go at the very bottom, and the last tree is seen, whole, at
// the bottom of the view. More trees come after it, and what is read stays.
#[test]
fn the_end_is_reached_where_estimates_are_wrong() {
    for (near, far) in [(12.0, 240.0), (200.0, 15.0)] {
        let app = App::new(2000, 50, |at| (100.0, if at < 500 { near } else { far }));
        let mut window = Window::new(with_all_controls(app));
        window.scroll_to(1.0e7);
        let foot = |window: &mut Window| {
            let (tree, look) = (window.tree("tree-1999"), window.look(Look::default()));
            tree.y + tree.height - look.top - look.bounds.height
        };
        let below = foot(&mut window);
        assert!((-30.0..=1.0).contains(&below), "{far}: {below} below");
        window.assert_no_blank("the end");
        let more = App::new(20, 20, |_| (100.0, 40.0)).woods.remove(0);
        let more = more.into_iter().map(|tree| Tree {
            name: format!("new-{}", tree.name),
            ..tree
        });
        window.app.woods.push(more.collect());
        window.settle();
        assert!((foot(&mut window) - below).abs() <= 1.0, "{far}: it moved");
    }
}

// The trees far down are twenty times as long as those that were laid out. The
// first frame after the jump has the one gone to at the top.
#[test]
fn a_jump_lands_where_estimates_are_wrong() {
    let app = App::new(2000, 50, |at| (100.0, if at < 500 { 12.0 } else { 240.0 }));
    let mut window = Window::new(with_all_controls(app));
    for to in ["tree-1500", "tree-3", "tree-1999", "tree-700"] {
        window.app.state.reveal(to.to_owned(), Reveal::Start);
        let first = window.seen(to);
        window.settle();
        let last = window.seen(to);
        if to == "tree-1999" {
            // The list ends too soon for it to come to the top.
            assert!((0.0..200.0).contains(&last), "{to}: {last}");
        } else {
            assert!(
                first.abs() <= 1.0 && last.abs() <= 1.0,
                "{to}: {first}, {last}"
            );
        }
        window.assert_no_blank(to);
    }
    window.app.state.reveal("tree-1200", Reveal::Nearest);
    window.settle();
    let seen = window.seen("tree-1200");
    assert!((-1.0..200.0).contains(&seen), "the nearest way: {seen}");
    window.app.state.reveal_group("wood-20");
    window.settle();
    assert!(
        (1.0..90.0).contains(&window.seen("tree-1000")),
        "a group with its heading"
    );
}

// The wheel goes up through trees that were never laid out and are not as long as
// they were taken to be: each turn moves what is read by what it says.
#[test]
fn the_wheel_moves_by_what_it_says_over_wrong_estimates() {
    let app = App::new(1000, 25, |at| (100.0, 10.0 + (at * 37 % 90) as f32));
    let mut window = Window::new(with_all_controls(app));
    window.go_to("tree-600");
    for at in (560..600).rev() {
        let tree = format!("tree-{at}");
        loop {
            let before = window.seen(&tree);
            if before >= 0.0 {
                break;
            }
            window.wheel(-60.0);
            let by = window.seen(&tree) - before;
            assert!((by - 60.0).abs() <= 1.0, "{tree} went by {by}");
        }
    }
}

// A tree above the one being read becomes longer, one that is built and one that
// is not: the one being read stays.
#[test]
fn an_item_grows_above_what_is_read() {
    let app = App::new(1000, 25, |_| (100.0, 40.0));
    let mut window = Window::new(with_all_controls(app));
    window.go_to("tree-600");
    for above in [598, 90] {
        let tree = window.app.trees().nth(above).expect("there is such a tree");
        tree.size.1 += 333.0;
        assert!(window.seen("tree-600").abs() <= 1.0, "after tree {above}");
    }
}

// A filter leaves every fiftieth tree, then none, then those far from what was
// read, and is cleared: what is shown is built, and what was read is at the top.
#[test]
fn a_filter_hides_and_shows() {
    let app = App::new(2000, 25, |_| (100.0, 40.0));
    let mut window = Window::new(with_all_controls(app));
    window.go_to("tree-1100");
    let mut filter = |is_shown: &dyn Fn(usize) -> bool| {
        for (at, tree) in window.app.trees().enumerate() {
            tree.hidden = !is_shown(at);
        }
        window.settle();
        let built = window.built();
        (
            built.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            window.top(),
        )
    };
    let (fiftieth, _) = filter(&|at| at % 50 == 0);
    assert!(fiftieth.contains(&1100) && fiftieth.iter().all(|at| at % 50 == 0));
    assert!(fiftieth.len() < 40, "{fiftieth:?}");
    assert_eq!(filter(&|_| false), (Vec::new(), 0.0));
    // What was read is hidden, and the next one shown stands for it.
    let (after, top) = filter(&|at| at % 50 == 7);
    assert!(top > 100.0 && after.contains(&1107), "{top}, {after:?}");
    assert_eq!(filter(&|at| at < 3).0, [0, 1, 2]);
    filter(&|_| true);
    assert!(window.seen("tree-1100").abs() <= 1.0);
    window.assert_no_blank("cleared");
}

// The window becomes narrower, so that every text takes more lines, then
// higher, and is as it was.
#[test]
fn a_resize_keeps_the_place_and_leaves_no_blank() {
    let mut app = App::new(1500, 25, |_| (100.0, 10.0));
    for (at, tree) in app.trees().enumerate() {
        tree.words = 3 + at % 40;
    }
    let mut window = Window::new(with_all_controls(app));
    window.go_to("tree-900");
    let rooms = [
        Size::new(260.0, 500.0),
        Size::new(260.0, 1900.0),
        Size::new(500.0, 1900.0),
        ROOM,
    ];
    for room in rooms {
        window.room = room;
        assert!(window.seen("tree-900").abs() <= 1.0, "at once in {room:?}");
        window.settle();
        assert!(window.seen("tree-900").abs() <= 1.0, "{room:?}");
        window.assert_no_blank("resized");
    }
}

// The list is a page. Its title is built wherever the reader is, and going to
// the very top shows it.
#[test]
fn the_head_of_a_page_is_always_built() {
    let mut app = App::new(1000, 25, |_| (100.0, 40.0));
    app.is_a_page = true;
    let mut window = Window::new(app);
    let title = |window: &Window| {
        let boxes = window.boxes();
        boxes.iter().any(|(path, _)| path == "trees/title")
    };
    for to in ["tree-0", "tree-700", "tree-999"] {
        window.go_to(to);
        assert!(title(&window), "{to}");
        window.assert_no_blank(to);
    }
    window.app.state.to_top();
    window.settle();
    assert_eq!(window.top(), 0.0);
    window.assert_no_blank("the very top");
}

fn with_all_controls(mut app: App) -> App {
    app.trees().for_each(|tree| tree.has_a_control = true);
    app
}

/// 400 trees, of which these have a control, in a window.
fn with_controls(at: &[usize]) -> Window {
    Window::new(app_with_controls(at))
}

fn app_with_controls(at: &[usize]) -> App {
    let mut app = App::new(400, 25, |_| (100.0, 40.0));
    for at in at {
        app.trees()
            .nth(*at)
            .expect("there is such a tree")
            .has_a_control = true;
    }
    app
}

// Tab goes from a control to the next, however many trees with none are between,
// brings it into view, goes on out of the list at its end, and all the way back.
#[test]
fn tab_goes_past_items_with_no_control_and_back() {
    let mut window = with_controls(&[0, 1, 170, 399]);
    window.focus("before");
    let way = ["tree-0", "tree-1", "tree-170", "tree-399", "after"];
    for next in way {
        assert_eq!(window.tab(true).as_deref(), Some(next));
        if next != "after" {
            let seen = window.seen(next);
            assert!((-1.0..340.0).contains(&seen), "{next} is at {seen}");
        }
    }
    let back = ["tree-399", "tree-170", "tree-1", "tree-0", "before"];
    for next in back {
        assert_eq!(window.tab(false).as_deref(), Some(next));
    }
}

// A person scrolls across, away from the list, and presses Tab. The next control is
// several views down in it, so the list gives it the focus itself, in a later frame. The
// page is told, and brings it into view. Tab is not let go of: what the window asks then
// is not to be what puts this right.
#[test]
fn a_page_goes_to_what_a_list_in_it_gives_the_focus() {
    let mut app = app_with_controls(&[0, 170]);
    app.is_far_across = true;
    let mut window = Window::new(app);
    // How far the control is right of the window's left edge, and whether it is seen
    let across = |window: &mut Window, name: &str| {
        let look = window.look(Look {
            find: Some(Id::new(name.to_owned())),
            ..Look::default()
        });
        assert_eq!(look.focused.as_deref(), Some(name));
        let at = look.found.expect("the control is built");
        let start = at.x - look.across;
        (start, start >= -1.0 && start + at.width <= ROOM.width + 1.0)
    };
    window.focus("tree-0");
    assert!(across(&mut window, "tree-0").1);
    let delta = mouse::ScrollDelta::Pixels { x: 2000.0, y: 0.0 };
    window.send(Event::Mouse(mouse::Event::WheelScrolled { delta }));
    window.settle();
    assert!(!across(&mut window, "tree-0").1, "it is scrolled away from");
    assert_eq!(window.tab_key(true), event::Status::Captured);
    window.settle();
    window.frame();
    let (start, is_seen) = across(&mut window, "tree-170");
    assert!(is_seen, "from {start}");
}

// Tab looks for the next control far down, which takes many frames. Meanwhile another
// is pressed. It has the focus and keeps it, and Tab goes on from there.
#[test]
fn a_press_while_tab_is_looking_keeps_the_focus() {
    let mut window = with_controls(&[1, 3, 390]);
    window.focus("tree-3");
    assert_eq!(window.tab_key(true), event::Status::Captured);
    window.frame();
    assert_eq!(
        window.focused().as_deref(),
        Some("tree-3"),
        "it still looks"
    );
    window.press("tree-1", true);
    assert_eq!(window.tab(true).as_deref(), Some("tree-3"));
    assert_eq!(window.tab(true).as_deref(), Some("tree-390"));
}

// The trees after the last control, and before the first, were never built, so
// the list has to look through them. It finds nothing, and one press has left the
// list all the same, to what is after it or before it. It is so each time: what one
// search found out is not kept for the next.
#[test]
fn one_tab_leaves_a_list_that_ends_with_no_control() {
    let mut window = with_controls(&[200]);
    for what in ["once", "again"] {
        for (forward, beside) in [(true, "after"), (false, "before")] {
            window.go_to("tree-200");
            window.focus("tree-200");
            assert_eq!(window.tab(forward).as_deref(), Some(beside), "{what}");
        }
    }
}

// A tree was built and had no control, by itself or for a Tab that looked in it, and
// is given one while it is far away. The next Tab goes to it.
#[test]
fn tab_finds_a_control_that_came_later() {
    for looked_in_before in [false, true] {
        let mut window = with_controls(&[2, 390]);
        window.go_to("tree-200");
        window.focus_far("tree-2");
        if looked_in_before {
            assert_eq!(window.tab(true).as_deref(), Some("tree-390"));
            assert_eq!(window.tab(false).as_deref(), Some("tree-2"));
        }
        let tree = window.app.trees().nth(200).expect("there is such a tree");
        tree.has_a_control = true;
        window.settle();
        assert_eq!(window.tab(true).as_deref(), Some("tree-200"));
    }
}

// An application gives a tree far away the key of one that is built, which is a
// mistake. Tab does not look for it for ever: it goes on to the next control.
#[test]
fn tab_ends_where_a_key_is_given_twice() {
    let mut window = with_controls(&[0, 2, 390]);
    window.focus("tree-2");
    let built = window.built().into_iter().map(|(at, _)| at);
    // The first that is left out, so the first that Tab would look in.
    let twin = built.max().expect("some are built") + 1;
    let twin = window.app.trees().nth(twin).expect("there is such a tree");
    twin.name = "tree-0".into();
    window.settle();
    assert_eq!(window.tab(true).as_deref(), Some("tree-390"));
}

// Nothing follows the list, or comes before it: the focus goes round, as it does
// in a window from the last control to the first. So it does in a dialog, and
// what is under the dialog never has it.
#[test]
fn one_tab_goes_round_from_a_list_at_the_end() {
    for in_a_dialog in [false, true] {
        for (beside, forward) in [("before", true), ("after", false)] {
            let mut window = with_controls(&[200]);
            window.in_a_dialog = in_a_dialog;
            window.app.beside = [beside].into();
            window.settle();
            window.go_to("tree-200");
            window.focus("tree-200");
            let to = window.tab(forward);
            assert_eq!(to.as_deref(), Some(beside), "in a dialog: {in_a_dialog}");
        }
    }
}

// With the list between two controls in a dialog, Tab leaves it for them.
#[test]
fn one_tab_leaves_a_list_in_a_dialog() {
    for (forward, beside) in [(true, "after"), (false, "before")] {
        let mut window = Window::shown(app_with_controls(&[200]), true);
        window.go_to("tree-200");
        window.focus("tree-200");
        assert_eq!(window.tab(forward).as_deref(), Some(beside));
    }
}

// Two windows of an application each have a control with the focus. The list's
// task moves the one in the list's window, whichever comes first, and leaves the
// other's where it is.
#[test]
fn tab_goes_on_in_the_lists_own_window() {
    for (forward, beside) in [(true, "after"), (false, "before")] {
        for list_first in [true, false] {
            let mut here = with_controls(&[2]);
            here.focus("tree-2");
            let mut there = with_controls(&[3]);
            there.focus("tree-3");
            let action = ListAction(crate::list_state::Said::TabGoesOn { forward });
            let task = here.app.state.update(action);
            if list_first {
                run(&mut [&mut here, &mut there], task);
            } else {
                run(&mut [&mut there, &mut here], task);
            }
            assert_eq!(here.focused().as_deref(), Some(beside));
            assert_eq!(there.focused().as_deref(), Some("tree-3"));
        }
    }
}

/// A windowed list and a whole one.
fn both(app: impl Fn() -> App) -> [Window; 2] {
    [true, false].map(|windowed| {
        let mut app = app();
        app.windowed = windowed;
        Window::new(app)
    })
}

// Every tree has a control and they are of many heights. Tab goes from one to the
// next, on and back, and each that has the focus is seen, tree and all. Some three
// have room in the view, and while the next is in view already the list stays.
#[test]
fn what_tab_goes_to_is_brought_into_view() {
    let heights = |at: usize| (100.0, 10.0 + (at * 37 % 90) as f32);
    for mut window in both(|| with_all_controls(App::new(300, 7, heights))) {
        window.focus("before");
        let way = (0..40).map(|at| (at, true));
        let way = way.chain((0..39).rev().map(|at| (at, false)));
        let mut stayed = 0;
        for (at, forward) in way {
            let next = format!("tree-{at}");
            let before = window.top();
            assert_eq!(window.tab(forward), Some(next.clone()));
            window.assert_seen(&next, before);
            stayed += usize::from(window.top() == before);
        }
        assert!(stayed > 4, "it stayed {stayed} times");
    }
}

// A control that is half in view is pressed. It has the focus and the list stays,
// also after a letter is typed in it.
#[test]
fn a_press_does_not_move_the_list() {
    let trees = |_| (100.0, 60.0);
    for mut window in both(|| with_all_controls(App::new(300, 300, trees))) {
        window.go_to("tree-20");
        window.wheel(12.0);
        let top = window.top();
        window.press("tree-20", false);
        assert_eq!(window.top(), top, "it is pressed");
        window.type_a_letter();
        assert_eq!(window.top(), top, "a letter is typed");
    }
}

// The focus goes to a control by Tab, and the reader scrolls away from it. They
// are not brought back, whatever they type. Tab from there shows the next control.
#[test]
fn a_reader_who_scrolls_away_is_left_alone() {
    let trees = |_| (100.0, 60.0);
    for mut window in both(|| with_all_controls(App::new(300, 300, trees))) {
        window.focus("before");
        window.tab(true);
        window.tab(true);
        window.wheel(9000.0);
        let top = window.top();
        assert!(top > 8000.0);
        window.frame();
        window.type_a_letter();
        assert_eq!(window.focused().as_deref(), Some("tree-1"));
        assert_eq!(window.top(), top);
        assert_eq!(window.tab(true).as_deref(), Some("tree-2"));
        window.assert_seen("tree-2", top);
    }
}

// The control that had the focus is left with a press beside the list, scrolled
// out of view, and gone back to with Tab: that is a change, though it is the same
// control. The list is short enough for it to be built all the time.
#[test]
fn a_control_that_is_gone_back_to_is_shown_again() {
    for mut window in both(|| with_all_controls(App::new(4, 4, |_| (100.0, 150.0)))) {
        window.go_to("tree-3");
        window.press("tree-3", true);
        window.press("after", true);
        window.scroll_to(0.0);
        assert_eq!(window.tab(false).as_deref(), Some("tree-3"));
        window.assert_seen("tree-3", 0.0);
    }
}

// A tree is three times as high as the view, with its control under it. The
// control is brought into view, and not the tree's top.
#[test]
fn a_control_far_down_a_long_item_is_shown() {
    let app = || {
        let mut app = with_all_controls(App::new(40, 40, |at| {
            (100.0, if at == 1 { 1500.0 } else { 40.0 })
        }));
        app.trees().for_each(|tree| tree.is_under = true);
        app
    };
    for mut window in both(app) {
        window.focus("before");
        for (tree, forward) in [("tree-0", true), ("tree-1", true), ("tree-2", true)] {
            let before = window.top();
            assert_eq!(window.tab(forward).as_deref(), Some(tree));
            window.assert_seen(tree, before);
        }
        // From above it, and from far below it.
        for from in [0.0, 1.0e6] {
            window.focus("tree-2");
            window.scroll_to(from);
            let before = window.top();
            assert_eq!(window.tab(false).as_deref(), Some("tree-1"));
            window.assert_seen("tree-1", before);
        }
    }
}

// In two columns a control's own tree is shown, and not the one beside it. The
// first column's are 420 high, which the view just has room for.
#[test]
fn a_control_in_the_second_column_is_shown() {
    let trees = |at| (100.0, if at < 12 { 330.0 } else { 25.0 });
    let mut app = with_all_controls(App::new(24, 12, trees));
    (app.windowed, app.is_in_two) = (false, true);
    let mut window = Window::new(app);
    window.room = Size::new(900.0, 500.0);
    window.settle();
    window.focus("tree-11");
    let mut stayed_for_a_cut_tree = false;
    for at in 12..24 {
        let next = format!("tree-{at}");
        let before = window.top();
        let control = window.control(&next);
        let view = window.look(Look::default()).bounds;
        let foot = view.y + view.height;
        let was_seen = control.y >= view.y && control.y + control.height <= foot;
        assert_eq!(window.tab(true), Some(next.clone()));
        window.assert_seen(&next, before);
        // The list stays, or comes up by no more than the tree needs.
        let (tree, look) = (window.tree(&next), window.look(Look::default()));
        let foot = look.top + look.bounds.height;
        let is_nearest = (foot - tree.y - tree.height).abs() <= 1.0;
        let stays = look.top == before;
        assert!(at == 12 || stays || is_nearest, "{next}");
        // Its foot can be out of view: it is the control that has to be seen.
        assert!(stays || !was_seen, "{next} was seen");
        stayed_for_a_cut_tree |= stays && tree.y + tree.height > foot + 1.0;
    }
    assert!(stayed_for_a_cut_tree);
}

// A window is drawn again and again while something in it is busy. The list looks
// for no control in such a frame, whether one has the focus or not.
#[test]
fn a_frame_that_changes_nothing_looks_at_nothing() {
    let trees = |_| (100.0, 60.0);
    for mut window in both(|| with_all_controls(App::new(300, 300, trees))) {
        for focused in [false, true] {
            if focused {
                window.focus("tree-1");
            }
            let visits = window.with_ui(|ui, renderer| {
                let mut frame = || {
                    let drawn = window::Event::RedrawRequested(Instant::now());
                    let _ = ui.update(
                        &[Event::Window(drawn)],
                        mouse::Cursor::Unavailable,
                        renderer,
                        &mut cosmic::iced::advanced::clipboard::Null,
                        &mut Vec::new(),
                    );
                };
                // The first takes in the layout.
                frame();
                VISITS.set(0);
                (0..5).for_each(|_| frame());
                VISITS.get()
            });
            assert_eq!(visits, 0, "focused: {focused}");
        }
    }
}

// The tree that has the focus is scrolled far away and keeps it. Another that was
// built beside it does not stay.
#[test]
fn the_item_that_has_the_focus_stays_built() {
    let mut window = with_controls(&[2, 3]);
    window.focus("tree-2");
    window.scroll_to(9000.0);
    assert_eq!(window.focused().as_deref(), Some("tree-2"));
    let numbers: Vec<_> = window.built().iter().map(|(at, _)| *at).collect();
    assert!(numbers.contains(&2) && !numbers.contains(&3), "{numbers:?}");
    window.assert_no_blank("far from the focus");
}

// A list with rows has one column, and says so where it was asked for two. So it does
// where the rows are all built, as a test has them that asks for mistakes.
#[test]
fn a_list_with_rows_in_two_columns_is_a_mistake() {
    let state = ListState::new();
    let trees = ["pine", "willow"].map(Vector::unit);
    for is_whole in [false, true] {
        let woods = ["hill", "shore"]
            .into_iter()
            .zip(&trees)
            .map(|(wood, trees)| {
                let rows = Rows::of(trees, |tree| *tree);
                Group::new(Kind::SettingsSection, wood).rows(rows, |_| block(40.0, 20.0))
            });
        let trees = list(&state, Message::Trees);
        let trees = if is_whole { trees.whole() } else { trees };
        let trees = trees.groups(woods);
        let two = trees.in_two_columns("shore", ColumnWidth::between(LEAST, TREES));
        let found = mistakes(two);
        assert_eq!(found, [("trees".to_owned(), Mistake::RowsInTwoColumns)]);
    }
}

/// What is wrong in a view of `list` alone.
fn mistakes(list: Scroller<'_, Message, High>) -> Vec<(String, Mistake)> {
    let view = stages([] as [Part<'_, Message>; 0], list.named("trees"));
    let found = view.problems(&renderer(), Size::new(900.0, 500.0));
    let found = found.into_iter();
    found.map(|found| (found.part, found.mistake)).collect()
}

// A list may be given 150 items and no more. Rows are not counted, however many there
// are and whether they are built or not.
#[test]
fn more_items_than_can_be_built_each_time_are_a_mistake() {
    let state = ListState::new();
    let many: Vector<_> = (0..400).map(|at| format!("row-{at}")).collect();
    let count = |items: usize| {
        let rows = Rows::of(&many, String::clone);
        let woods = [
            Group::new(Kind::RowList, "hill").rows(rows, |_| block(40.0, 20.0)),
            Group::new(Kind::RowList, "shore").items_where(
                0..items,
                |at| format!("item-{at}"),
                |at| at % 2 == 0,
                |_| block(40.0, 20.0),
            ),
        ];
        let trees = list(&state, Message::Trees).whole().groups(woods);
        mistakes(trees.in_one_column(ColumnWidth::between(LEAST, TREES)))
    };
    assert_eq!(count(150), []);
    let too_many = Mistake::TooManyItems { items: 151 };
    assert_eq!(count(151), [("trees".to_owned(), too_many)]);
}

// The last of 300 rows is wider than its column can be. A test that has the list built
// whole is told, and one that has it as the reader does is not.
#[test]
fn a_mistake_in_a_row_far_away_is_found_in_the_whole_list() {
    let state = ListState::new();
    let trees: Vector<_> = (0..300).map(|at| format!("tree-{at}")).collect();
    let found = |is_whole: bool| {
        let rows = Rows::of(&trees, String::clone);
        let part = |tree: &String| {
            let width = if tree == "tree-299" { 260.0 } else { 40.0 };
            block(width, 20.0)
        };
        let new = list(&state, Message::Trees);
        let new = if is_whole { new.whole() } else { new };
        let list = new.groups([Group::new(Kind::RowList, "wood").rows(rows, part)]);
        mistakes(list.in_one_column(ColumnWidth::between(LEAST, TREES)))
    };
    let parts = |is_whole| found(is_whole).into_iter().map(|(part, _)| part);
    assert_eq!(parts(false).count(), 0);
    let wood = "trees/columns/column-1/wood";
    assert_eq!(
        parts(true).collect::<Vec<_>>(),
        [format!("{wood}/tree-299")]
    );
}

// A group of rows and one of items in one list: the items are built wherever the reader
// is, and a jump goes from the one to the other.
#[test]
fn a_list_may_have_rows_and_items() {
    let mut state = ListState::new();
    let trees: Vector<_> = (0..500).map(|at| format!("tree-{at}")).collect();
    let renderer = renderer();
    let mut built = |to: &'static str| {
        state.reveal(to, Reveal::Start);
        let rows = Rows::of(&trees, String::clone);
        let boats = ["sloop", "ketch"];
        let list = list(&state, Message::Trees).groups([
            Group::new(Kind::RowList, "wood").rows(rows, |_| block(40.0, 20.0)),
            Group::new(Kind::RowList, "harbour").items(boats, |boat| *boat, |_| block(40.0, 20.0)),
        ]);
        let list = list.in_one_column(ColumnWidth::between(LEAST, TREES));
        let view = stages([] as [Part<'_, Message>; 0], list.named("trees"));
        let boxes = view.shown(&renderer, ROOM).boxes().into_iter();
        let last = |(path, _): (String, _)| path.rsplit('/').next().map(str::to_owned);
        boxes.filter_map(last).collect::<Vec<_>>()
    };
    for (to, far) in [
        ("tree-250", "tree-0"),
        ("sloop", "tree-250"),
        ("tree-0", "tree-250"),
    ] {
        let built = built(to);
        let has = |name: &str| built.iter().any(|part| part == name);
        assert!(has(to) && has("sloop") && has("ketch"), "{to}: {built:?}");
        assert!(!has(far), "{to}: {built:?}");
    }
}
