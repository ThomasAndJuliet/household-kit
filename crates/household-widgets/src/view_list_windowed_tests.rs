// SPDX-License-Identifier: GPL-3.0-only

//! A windowed list in a view that is mounted as an application's is. What it
//! shows is compared with the same list whole wherever that can be.

use super::part_tests::block;
use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::widget::operation::{Focusable, Scrollable, focusable};
use cosmic::iced::advanced::widget::{Id, Operation, operation::Outcome};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Event, Point, Rectangle, Vector, event, keyboard, mouse, window};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

#[path = "view_list_bench.rs"]
mod bench;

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
        cosmic::iced::widget::text_input("", "abc")
            .id(Id::new(self.0.clone()))
            .on_input(|_| Message::Typed)
            .width(120)
            .into()
    }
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
    hidden: bool,
}

/// Trees in woods, between two controls that are not the list's.
struct App {
    state: ListState,
    woods: Vec<Vec<Tree>>,
    windowed: bool,
    /// The list is a page's, with its title in the scroller.
    is_a_page: bool,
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
                hidden: false,
            })
            .collect();
        Self {
            state: ListState::new(),
            woods: trees.chunks(wood).map(<[_]>::to_vec).collect(),
            windowed: true,
            is_a_page: false,
            made: Rc::default(),
        }
    }

    fn trees(&mut self) -> impl Iterator<Item = &mut Tree> {
        self.woods.iter_mut().flatten()
    }

    fn view(&self) -> View<'static, Message> {
        let list = list(&self.state, Message::Trees);
        let list = if self.windowed { list.windowed() } else { list };
        let list = list.groups(self.woods.iter().enumerate().map(|(at, trees)| {
            let made = self.made.clone();
            Group::new(Kind::SettingsSection, format!("wood-{at}"))
                .heading(Label::new(format!("Wood {at}")))
                .framed(Kind::SettingsCard, "card")
                .items_where(
                    trees.clone(),
                    |tree| tree.name.clone(),
                    |tree| !tree.hidden,
                    move |tree| {
                        made.set(made.get() + 1);
                        let (width, height) = tree.size;
                        let words =
                            (tree.words > 0).then(|| Label::new("pine ".repeat(tree.words)).into());
                        let control = tree.has_a_control.then(|| TextBox(tree.name).into());
                        let block = block(width, height).into();
                        column(
                            Kind::GroupRelated,
                            [control, Some(block), words].into_iter().flatten(),
                        )
                    },
                )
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
        let trees = list.in_one_column(width).grows().named("trees");
        let control = |name: &str| TextBox(name.to_owned()).into_part();
        stages(
            last,
            column(
                Kind::GroupSeparate,
                [control("before"), trees, control("after")],
            ),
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
    bounds: Rectangle,
    focused: Option<String>,
    /// The control to look for, and the top of its box.
    find: Option<Id>,
    found: Option<f32>,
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
        at: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some(y) = self.scroll_to {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
        (self.top, self.bounds) = (at.y, bounds);
    }
    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if self.find.is_some() && self.find.as_ref() == id {
            self.found = Some(bounds.y);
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
    room: Size,
    renderer: cosmic::Renderer,
    cache: Option<Cache>,
}

impl Window {
    fn new(app: App) -> Self {
        let mut window = Self {
            app,
            room: ROOM,
            renderer: renderer(),
            cache: None,
        };
        window.settle();
        window
    }

    fn with_ui<T>(&mut self, run: impl FnOnce(&mut Ui<'_>, &mut cosmic::Renderer) -> T) -> T {
        let cache = self.cache.take().unwrap_or_default();
        let view: Element<'_, Message> = self.app.view().into();
        let mut ui = UserInterface::build(view, self.room, cache, &mut self.renderer);
        let out = run(&mut ui, &mut self.renderer);
        self.cache = Some(ui.into_cache());
        out
    }

    /// Give a view that is built anew `event`, and say what it sent and whether
    /// it kept the event for itself.
    fn send(&mut self, event: Event) -> (usize, event::Status) {
        let at = Point::new(self.room.width / 2.0, self.room.height / 2.0);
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
                self.app.state.update(action);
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

    fn scroll_to(&mut self, top: f32) {
        self.look(Look {
            scroll_to: Some(top),
            ..Look::default()
        });
        self.settle();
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

    /// Press Tab as a person does: where no widget keeps it for itself, the
    /// application's window goes on to the next control.
    fn tab(&mut self, forward: bool) -> Option<String> {
        let key = keyboard::Key::Named(keyboard::key::Named::Tab);
        let modifiers = if forward {
            keyboard::Modifiers::empty()
        } else {
            keyboard::Modifiers::SHIFT
        };
        let (_, status) = self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            modifiers,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Tab),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
        }));
        if status == event::Status::Ignored {
            let mut step: Box<dyn Operation> = if forward {
                Box::new(focusable::focus_next())
            } else {
                Box::new(focusable::focus_previous())
            };
            loop {
                self.with_ui(|ui, renderer| ui.operate(renderer, &mut *step));
                match step.finish() {
                    Outcome::Chain(next) => step = next,
                    Outcome::None | Outcome::Some(()) => break,
                }
            }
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
        look.found.expect("the tree is built") - look.bounds.y - look.top
    }

    /// Nothing that the reader sees is left out: the trees in the view follow
    /// one another, with no more between them than a heading has.
    fn assert_no_blank(&mut self, what: &str) {
        let look = self.look(Look::default());
        let (top, end) = (look.top, look.top + look.bounds.height);
        let mut at = top;
        for (_, tree) in self.built() {
            if tree.y + tree.height > top && tree.y < end {
                assert!(tree.y - at < 90.0, "{what}: blank from {at} to {}", tree.y);
                at = tree.y + tree.height;
            }
        }
        assert!(end - at < 90.0, "{what}: blank from {at} to {end}");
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
    let mut window = Window::new(app);
    window.assert_no_blank("the first view");
    for to in [20_000.0, 90_000.0, 1.0e7, 50_000.0, 3000.0, 0.0] {
        window.scroll_to(to);
        window.assert_no_blank("dragged");
    }
    for _ in 0..60 {
        window.wheel(170.0);
        window.assert_no_blank("by the wheel");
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

/// 400 trees, of which these have a control.
fn with_controls(at: &[usize]) -> Window {
    let mut app = App::new(400, 25, |_| (100.0, 40.0));
    for at in at {
        app.trees()
            .nth(*at)
            .expect("there is such a tree")
            .has_a_control = true;
    }
    Window::new(app)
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

// The trees after the last control were never built, so the first Tab has to look
// through them. It finds nothing and the focus stays; the next one goes on out of
// the list. Back among trees that are known to have none, one is enough.
#[test]
fn tab_leaves_a_list_that_ends_with_no_control() {
    let mut window = with_controls(&[2]);
    window.focus("tree-2");
    assert_eq!(window.tab(true).as_deref(), Some("tree-2"), "it looks");
    assert_eq!(window.tab(true).as_deref(), Some("after"));
    window.focus("tree-2");
    assert_eq!(window.tab(true).as_deref(), Some("after"), "it knows");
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

// A windowed list has one column, and says so where it was asked for two.
#[test]
fn a_windowed_list_in_two_columns_is_a_mistake() {
    let state = ListState::new();
    let woods = ["hill", "shore"].map(|wood| {
        Group::new(Kind::SettingsSection, wood).items([wood], |tree| *tree, |_| block(40.0, 20.0))
    });
    let trees = list(&state, Message::Trees).windowed().groups(woods);
    let two = trees.in_two_columns("shore", ColumnWidth::between(LEAST, TREES));
    let view = stages([] as [Part<'_, Message>; 0], two.named("trees"));
    let found = view.problems(&renderer(), Size::new(900.0, 500.0));
    let found: Vec<_> = found
        .into_iter()
        .map(|found| (found.part, found.mistake))
        .collect();
    assert_eq!(found, [("trees".to_owned(), Mistake::WindowedInTwoColumns)]);
}
