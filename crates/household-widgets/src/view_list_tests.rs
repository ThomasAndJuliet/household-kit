// SPDX-License-Identifier: GPL-3.0-only

//! A list in a view that is mounted as an application's is: built, laid out by
//! the toolkit, given events and resized, with what it sends taken in.

use super::part_tests::block;
use super::*;
use crate::test_renderer::renderer;
use crate::window::fixture::Mounted;
use cosmic::iced::advanced::widget::operation::{Focusable, Scrollable, TextInput};
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Event, Point, Rectangle, Vector, keyboard, mouse, window};
use std::time::Instant;

mod measures {
    use crate::view::Measure;

    /// The most a column of trees is given.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const TREES: Measure = Measure::named("TREES", 400.0);
    /// The least width of each of two columns.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const BESIDE: Measure = Measure::named("BESIDE", 280.0);
    /// The least width of one column.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const ALONE: Measure = Measure::named("ALONE", 240.0);
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Trees(ListAction),
    /// What a text box holds once a key was typed in it.
    Typed(String),
}

/// A text box with no id, holding `abc`: nothing but what is round it keeps
/// its caret.
#[derive(Clone, Value)]
struct TextBox;

impl<'a> Leaf<'a, Message> for TextBox {
    fn view(&self, _: Level) -> Element<'a, Message> {
        cosmic::iced::widget::text_input("", "abc")
            .on_input(Message::Typed)
            .width(120)
            .into()
    }
}

/// What a tree's item holds under its words.
#[derive(Clone, Copy, PartialEq)]
enum Holds {
    /// A strip 100 wide over something 3000 wide.
    Strip,
    TextBox,
}

/// A page of trees in four woods: a search box over a list, which has two
/// columns, one, or is in one scroller with the search box, as the room
/// allows.
struct App {
    trees: ListState,
    /// The trees of each wood, with how many words each has.
    woods: Vec<(&'static str, Vec<(&'static str, usize)>)>,
    hidden: Vec<&'static str>,
    holds: Holds,
}

/// The rooms that choose the three stages.
const TWO: Size = Size::new(760.0, 420.0);
const ONE: Size = Size::new(420.0, 420.0);
const WHOLE: Size = Size::new(420.0, 120.0);

impl App {
    fn new(holds: Holds) -> Self {
        Self {
            trees: ListState::new(),
            woods: vec![
                ("hill", vec![("pine", 30), ("elm", 4), ("larch", 50)]),
                ("dale", vec![("oak", 12), ("ash", 40)]),
                ("shore", vec![("willow", 25), ("cedar", 8), ("rowan", 60)]),
                ("bank", vec![("alder", 35), ("hazel", 5), ("birch", 45)]),
            ],
            hidden: Vec::new(),
            holds,
        }
    }

    fn list(&self) -> List<'_, Message> {
        list(&self.trees, Message::Trees).groups(self.woods.iter().map(|(wood, trees)| {
            Group::new(Kind::SettingsSection, *wood)
                .heading(Label::new(*wood))
                .framed(Kind::SettingsCard, "card")
                .items_where(
                    trees,
                    |(tree, _)| *tree,
                    |(tree, _)| !self.hidden.contains(tree),
                    |(tree, words)| {
                        let words = Label::new(format!("{tree} ").repeat(*words));
                        let holds: Part<'_, Message> = match self.holds {
                            Holds::Strip => sideways(block(3000.0, 10.0)).named("strip"),
                            Holds::TextBox => TextBox.named("text"),
                        };
                        column(Kind::GroupRelated, [words.into(), holds])
                    },
                )
        }))
    }

    fn view<'a>(&'a self) -> View<'a, Message> {
        let search: Part<'a, Message> = item(TextBox.into(), "search");
        let list = self.list();
        let page = |trees: Scroller<'a, Message, High>| {
            let trees = trees.ranges_from(Extent::lines(6)).grows().named("trees");
            column(Kind::Page, [search.clone(), trees]).named("page")
        };
        let beside = ColumnWidth::between(measures::BESIDE, measures::TREES);
        let alone = ColumnWidth::between(measures::ALONE, measures::TREES);
        stages(
            [
                page(list.in_two_columns("shore", beside)),
                page(list.in_one_column(alone)),
            ],
            list.in_a_page(ColumnWidth::up_to(measures::TREES), |columns| {
                column(
                    Kind::Page,
                    [
                        search.clone(),
                        column(Kind::GroupSeparate, [columns]).named("trees"),
                    ],
                )
            })
            .named("page"),
        )
    }
}

type Ui<'a> = UserInterface<'a, Message, cosmic::Theme, Renderer>;

/// Reads every scrollable, and first scrolls the one numbered `to.0`. A
/// scrollable comes after those in it, so the list's is the last.
#[derive(Default)]
struct Scrolls {
    to: Option<(usize, Vector)>,
    found: Vec<Vector>,
}

impl Operation for Scrolls {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        at: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some((which, to)) = self.to
            && which == self.found.len()
        {
            state.scroll_to(AbsoluteOffset {
                x: Some(to.x),
                y: Some(to.y),
            });
        }
        self.found.push(at);
    }
}

/// Gives the text box of this number the focus, and takes it from every other.
struct Focus {
    in_box: usize,
    met: usize,
}

impl Operation for Focus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
        if self.met == self.in_box {
            state.focus();
        } else {
            state.unfocus();
        }
        self.met += 1;
    }
}

/// Puts the caret of the text box of this number after its first letter. A box
/// that is given the focus has its caret at its end, so this comes after.
struct Caret {
    in_box: usize,
    met: usize,
}

impl Operation for Caret {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text_input(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn TextInput) {
        if self.met == self.in_box {
            state.move_cursor_to(1);
        }
        self.met += 1;
    }
}

/// `App` in a window.
struct Window {
    app: App,
    room: Size,
    renderer: Renderer,
    cache: Option<Cache>,
    /// Everything the view sent.
    sent: Vec<Message>,
}

impl Window {
    fn new(app: App, room: Size) -> Self {
        let mut window = Self {
            app,
            room,
            renderer: renderer(),
            cache: None,
            sent: Vec::new(),
        };
        window.frame();
        window
    }

    /// The view built anew over what the last build kept, for `run`. Nothing
    /// that `run` does reaches the application but by `send`.
    fn with_ui<T>(&mut self, run: impl FnOnce(&mut Ui<'_>, &mut Renderer) -> T) -> T {
        let cache = self.cache.take().unwrap_or_default();
        let view: Element<'_, Message> = self.app.view().into();
        let mut ui = UserInterface::build(view, self.room, cache, &mut self.renderer);
        let out = run(&mut ui, &mut self.renderer);
        self.cache = Some(ui.into_cache());
        out
    }

    /// Give the view `event`, with the pointer at the middle of the window's
    /// lower half, and the application what it sends.
    fn send(&mut self, event: Event) -> Vec<Message> {
        let at = Point::new(self.room.width / 2.0, self.room.height * 0.75);
        let sent = self.with_ui(|ui, renderer| {
            let mut sent = Vec::new();
            let _ = ui.update(
                &[event],
                mouse::Cursor::Available(at),
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut sent,
            );
            sent
        });
        for message in sent.clone() {
            if let Message::Trees(action) = message {
                drop(self.app.trees.update::<Message>(action));
            }
        }
        self.sent.extend(sent.clone());
        sent
    }

    /// The window is drawn, until the view has nothing more to say of it.
    fn frame(&mut self) {
        for _ in 0..4 {
            let drawn = window::Event::RedrawRequested(Instant::now());
            if self.send(Event::Window(drawn)).is_empty() {
                return;
            }
        }
        panic!("a view that is drawn goes on sending");
    }

    /// The window has this size now, and the application is asked for its view
    /// after.
    fn resize(&mut self, room: Size) {
        self.room = room;
        self.frame();
    }

    /// The window has these sizes one after another, and the application is
    /// asked for no view between them: the toolkit lays out the one it has.
    fn resize_with_no_new_view(&mut self, rooms: &[Size]) {
        let cache = self.cache.take().unwrap_or_default();
        let view: Element<'_, Message> = self.app.view().into();
        let mut ui = UserInterface::build(view, self.room, cache, &mut self.renderer);
        for room in rooms {
            ui = ui.relayout(*room, &mut self.renderer);
            self.room = *room;
        }
        self.cache = Some(ui.into_cache());
    }

    fn stage(&self) -> Option<usize> {
        self.app.view().shown(&self.renderer, self.room).stage()
    }

    /// Every scrollable's offset.
    fn scrolled(&mut self) -> Vec<Vector> {
        let mut read = Scrolls::default();
        self.with_ui(|ui, renderer| ui.operate(renderer, &mut read));
        read.found
    }

    /// How far down the list's scroller is.
    fn top(&mut self) -> f32 {
        self.scrolled().last().expect("the list scrolls").y
    }

    /// Scroll the scrollable numbered `which` as an operation of the
    /// application's does: the view is given no event, and says nothing.
    fn scroll(&mut self, which: usize, to: Vector) {
        let mut scroll = Scrolls {
            to: Some((which, to)),
            found: Vec::new(),
        };
        self.with_ui(|ui, renderer| ui.operate(renderer, &mut scroll));
    }

    /// Scroll the list's scroller, which comes after every strip.
    fn scroll_list(&mut self, to: f32) {
        let which = self.scrolled().len() - 1;
        self.scroll(which, Vector::new(0.0, to));
    }

    /// Where the part whose last name is `name` is seen, down from the top of
    /// the list's scroller.
    fn seen(&mut self, name: &str) -> f32 {
        let top = self.top();
        let shown = self.app.view().shown(&self.renderer, self.room);
        let boxes = shown.boxes();
        let bounds = |found: &dyn Fn(&str) -> bool| {
            let mut found = boxes.iter().filter(|(path, _)| found(path));
            let (_, bounds) = found.next().expect("the part is shown");
            *bounds
        };
        let last = |path: &str| path.rsplit('/').next() == Some(name);
        let scroller = if self.room == WHOLE {
            "page"
        } else {
            "page/trees"
        };
        bounds(&last).y - bounds(&|path| path == scroller).y - top
    }

    fn put_caret_in(&mut self, in_box: usize) {
        let mut focus = Focus { in_box, met: 0 };
        let mut caret = Caret { in_box, met: 0 };
        self.with_ui(|ui, renderer| {
            ui.operate(renderer, &mut focus);
            ui.operate(renderer, &mut caret);
        });
        assert!(focus.met > in_box && focus.met == caret.met);
    }

    /// What typing `x` sends: the text of the one box that has the focus.
    fn typed(&mut self) -> Vec<Message> {
        let key = keyboard::Key::Character("x".into());
        let sent = self.send(Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyX),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: Some("x".into()),
            repeat: false,
        }));
        let typed = |message: &Message| matches!(message, Message::Typed(_));
        sent.into_iter().filter(typed).collect()
    }
}

/// How far each strip in `scrolled` is, without the list's own scroller.
fn strips(scrolled: &[Vector]) -> Vec<f32> {
    let strips = scrolled.split_last().map(|(_, strips)| strips);
    strips.unwrap_or_default().iter().map(|at| at.x).collect()
}

// The rooms of these tests choose the three stages.
#[test]
fn the_rooms_choose_the_stages() {
    let mut window = Window::new(App::new(Holds::TextBox), TWO);
    for (stage, room) in [TWO, ONE, WHOLE].into_iter().enumerate() {
        window.resize(room);
        assert_eq!(window.stage(), Some(stage));
        let problems = window.app.view().problems(&window.renderer, room);
        assert_eq!(problems, [], "{room:?}");
    }
}

// Two items' strips are at 10 and 30. The first is hidden: the one that is
// left is at 30.
#[test]
fn an_item_keeps_its_state_as_its_neighbours_come_and_go() {
    let mut window = Window::new(App::new(Holds::Strip), ONE);
    window.scroll(0, Vector::new(10.0, 0.0));
    window.scroll(1, Vector::new(30.0, 0.0));
    assert_eq!(strips(&window.scrolled())[..3], [10.0, 30.0, 0.0]);
    window.app.hidden = vec!["pine"];
    assert_eq!(strips(&window.scrolled())[..2], [30.0, 0.0]);
    window.app.hidden = vec!["pine", "larch"];
    assert_eq!(strips(&window.scrolled())[..2], [30.0, 0.0]);
}

// An item is the same item in another column and in another group: willow, the
// first of the second column, goes to the last place of the first.
#[test]
fn a_strip_in_an_item_follows_the_item_to_another_group_and_stage() {
    let mut window = Window::new(App::new(Holds::Strip), TWO);
    window.scroll(5, Vector::new(70.0, 0.0));
    let at_willow = |window: &mut Window| {
        let found = strips(&window.scrolled());
        assert_eq!(
            found.iter().filter(|at| **at != 0.0).count(),
            1,
            "{found:?}"
        );
        found[5]
    };
    for room in [TWO, ONE, WHOLE, TWO] {
        window.resize(room);
        assert_eq!(at_willow(&mut window), 70.0, "{room:?}");
    }
    window.resize_with_no_new_view(&[ONE, WHOLE, TWO, WHOLE]);
    assert_eq!(at_willow(&mut window), 70.0);
    window.resize(TWO);
    let willow = window.app.woods[2].1.remove(0);
    window.app.woods[1].1.push(willow);
    assert_eq!(at_willow(&mut window), 70.0);
}

// Text being typed in the second column goes on being typed, at the caret, when
// the two columns become one, and in the last stage.
#[test]
fn a_text_box_in_the_second_column_keeps_its_caret() {
    let mut window = Window::new(App::new(Holds::TextBox), TWO);
    // The search box, the five trees of the first column, then cedar.
    window.put_caret_in(7);
    let there = [Message::Typed("axbc".to_owned())];
    for room in [TWO, ONE, WHOLE, ONE, TWO] {
        window.resize(room);
        assert_eq!(window.typed(), there, "{room:?}");
        window.put_caret_in(7);
    }
    window.resize_with_no_new_view(&[ONE, WHOLE]);
    assert_eq!(window.typed(), there);
}

// The same of the search box, which stands over the list in two stages and in
// the list's scroller in the last. Its page names it alike in each.
#[test]
fn the_search_box_keeps_its_caret_in_the_last_stage() {
    let mut window = Window::new(App::new(Holds::TextBox), TWO);
    window.put_caret_in(0);
    let there = [Message::Typed("axbc".to_owned())];
    for room in [ONE, WHOLE, TWO, WHOLE] {
        window.resize(room);
        assert_eq!(window.typed(), there, "{room:?}");
        window.put_caret_in(0);
    }
    window.resize_with_no_new_view(&[TWO, WHOLE, ONE]);
    assert_eq!(window.typed(), there);
}

// The item at the top of the view is there after every change of stage, though
// every item above it has another height, and in two columns some of them stand
// beside it. With a new view for each size, and with none.
#[test]
fn the_item_being_read_stays_through_every_change_of_stage() {
    for tree in ["oak", "willow", "cedar"] {
        let mut window = Window::new(App::new(Holds::TextBox), ONE);
        window.app.trees.reveal(tree, Reveal::Start);
        window.frame();
        assert!(window.top() > 100.0, "{tree}");
        assert!(window.seen(tree).abs() <= 1.0, "{tree}");
        for room in [WHOLE, ONE, WHOLE] {
            window.resize(room);
            assert!(window.seen(tree).abs() <= 1.0, "{tree} in {room:?}");
        }
        window.resize_with_no_new_view(&[TWO, ONE, WHOLE, ONE]);
        assert!(window.seen(tree).abs() <= 1.0, "{tree}, with no new view");
    }
    // Larch can be at the top in two columns also.
    let mut window = Window::new(App::new(Holds::TextBox), TWO);
    window.app.trees.reveal("larch", Reveal::Start);
    window.frame();
    for room in [TWO, ONE, WHOLE, TWO] {
        window.resize(room);
        assert!(window.seen("larch").abs() <= 1.0, "larch in {room:?}");
    }
}

// The scroller is moved, and the list is laid out before anything has told it
// so: the scroll stands. So it does where the layout is another one: what was
// scrolled to is what is read there.
#[test]
fn a_scroll_not_yet_reported_is_not_undone_by_a_layout() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("elm", Reveal::Start);
    window.frame();
    let to = window.top() + 200.0;
    window.scroll_list(to);
    assert_eq!(window.top(), to);
    window.app.trees.reveal("willow", Reveal::Start);
    window.frame();
    let willow = window.top();
    window.app.trees.reveal("elm", Reveal::Start);
    window.frame();
    window.scroll_list(willow);
    window.resize_with_no_new_view(&[WHOLE]);
    assert!(window.seen("willow").abs() <= 1.0);
}

// The list is not shown for a while, and its scroller is a new one when it is
// shown again, at its top as every new one. That says nothing of the reader.
#[test]
fn a_new_scroller_is_put_where_the_reader_was() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("willow", Reveal::Start);
    window.frame();
    let top = window.top();
    window.cache = None;
    assert_eq!(window.top(), top);
    window.cache = None;
    window.resize(WHOLE);
    assert!(window.seen("willow").abs() <= 1.0);
}

// The view begins in the middle of an item, and does so in every stage that has
// as much of it.
#[test]
fn a_place_in_the_middle_of_an_item_stays_through_a_change_of_stage() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("larch", Reveal::Start);
    window.frame();
    let to = window.top() + 40.0;
    window.scroll_list(to);
    for room in [ONE, WHOLE, TWO, ONE] {
        window.resize(room);
        assert!((window.seen("larch") + 40.0).abs() <= 1.0, "{room:?}");
    }
    window.resize_with_no_new_view(&[WHOLE]);
    assert!((window.seen("larch") + 40.0).abs() <= 1.0);
}

// Scrolled to its very end, the list is there again after stages that end
// elsewhere.
#[test]
fn the_very_end_is_the_place_as_any_other() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.scroll_list(1.0e6);
    window.frame();
    let end = window.top();
    assert!(end > 200.0 && end < 1.0e5, "{end}");
    for room in [WHOLE, TWO, WHOLE] {
        window.resize(room);
        window.resize(ONE);
        assert_eq!(window.top(), end, "after {room:?}");
    }
    window.resize_with_no_new_view(&[WHOLE, TWO, ONE]);
    assert_eq!(window.top(), end);
}

// The nearest way brings an item just into view: from above its end to the
// bottom of the view, from below its start to the top, and one in view not at
// all.
#[test]
fn the_nearest_way_moves_no_more_than_it_must() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    let mut go = |tree| {
        window.app.trees.reveal(tree, Reveal::Nearest);
        window.frame();
        (window.top(), window.seen(tree))
    };
    let (top, oak) = go("oak");
    assert!(top > 0.0 && oak > 100.0, "{top} {oak}");
    assert_eq!(go("oak"), (top, oak));
    let (up, pine) = go("pine");
    assert!(up < top && pine.abs() <= 1.0, "{up} {pine}");
}

// What a view would show in another room is asked, which only measures: the
// reader is not there. A scroll that was not read yet is still read among what
// is on the screen.
#[test]
fn a_view_that_is_only_measured_moves_no_reader() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("willow", Reveal::Start);
    window.frame();
    let willow = window.top();
    window.app.trees.reveal("elm", Reveal::Start);
    window.frame();
    window.scroll_list(willow);
    let measured = window.app.view().shown(&window.renderer, WHOLE).stage();
    assert_eq!(measured, Some(2));
    window.resize(TWO);
    window.resize(WHOLE);
    assert!(window.seen("willow").abs() <= 1.0);
}

// In a dialog, which the toolkit lays out apart from the window's view, a list
// keeps its reader and its items' state as it does anywhere.
#[test]
fn a_list_in_a_dialog_keeps_its_place_and_its_items() {
    let state = ListState::new();
    let view = || super::kept_tests::shown(true, woods(&state));
    let mut window = Mounted::new(ONE);
    let mut scrolled = |room: Size, to: Option<(usize, Vector)>| {
        window.resize(room);
        window.frame(&view, Instant::now());
        let mut read = Scrolls {
            to,
            found: Vec::new(),
        };
        window.operate(&view, &mut read);
        read.found
    };
    // The strips of pine and willow, and then the list.
    scrolled(ONE, Some((1, Vector::new(70.0, 0.0))));
    scrolled(ONE, Some((2, Vector::new(0.0, 1100.0))));
    let there = scrolled(ONE, None);
    assert_eq!((there[1].x, there[2].y), (70.0, 1100.0));
    let beside = scrolled(TWO, None);
    assert_eq!(beside[1].x, 70.0);
    assert!(beside[2].y > 100.0 && beside[2].y < 900.0, "{beside:?}");
    assert_eq!(scrolled(ONE, None), there);
}

// The wheel moves the list, and what it brought to the top stays there.
#[test]
fn the_wheel_moves_the_reader() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -300.0 },
    }));
    window.frame();
    let top = window.top();
    assert!(top > 100.0, "{top}");
    window.resize(WHOLE);
    window.resize(ONE);
    assert_eq!(window.top(), top);
}

// Two frames of one view, which is laid out once, and what each event sends: the
// first frame, a move of the pointer, and the wheel, which moves the list to
// other groups.
#[test]
fn a_scroll_is_told_with_its_own_event() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    let wheel = mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -5000.0 },
    };
    let at = Point::new(200.0, 300.0);
    let events = [
        Event::Window(window::Event::RedrawRequested(Instant::now())),
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(wheel),
    ];
    let sent = window.with_ui(|ui, renderer| {
        events.map(|event| {
            let mut sent = Vec::new();
            let _ = ui.update(
                &[event],
                mouse::Cursor::Available(at),
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut sent,
            );
            sent.len()
        })
    });
    assert_eq!(sent, [0, 0, 1]);
}

/// A view that borrows nothing: two woods of one tree, each a strip 900 high,
/// in two columns or in one.
fn woods(state: &ListState) -> View<'static, Message> {
    let woods = [("hill", "pine"), ("shore", "willow")].map(|(wood, tree)| {
        Group::new(Kind::SettingsSection, wood).items(
            [tree],
            |tree| *tree,
            |_| sideways(block(3000.0, 900.0)).named("strip"),
        )
    });
    let woods = list(state, Message::Trees).groups(woods);
    let beside = ColumnWidth::between(measures::BESIDE, measures::TREES);
    let alone = ColumnWidth::up_to(measures::TREES);
    stages(
        [woods.in_two_columns("shore", beside).named("woods")],
        woods.in_one_column(alone).named("woods"),
    )
}

// An application that takes in nothing of what a list sends is told each change
// once, however many frames follow.
#[test]
fn an_application_that_does_not_listen_is_told_once() {
    let mut deaf = ListState::new();
    let mut window = Mounted::new(ONE);
    let mut frames = |state: &ListState| {
        let shown = || woods(state).into();
        let mut sent = 0;
        for _ in 0..3 {
            sent += window.frame(&shown, Instant::now()).len();
        }
        sent
    };
    assert_eq!(frames(&deaf), 1);
    assert_eq!(frames(&deaf), 0);
    deaf.reveal_group("shore");
    assert_eq!(frames(&deaf), 1);
}

// A slow scroll goes by less than a pixel for each event, and after each the
// view is built and laid out again. It adds up.
#[test]
fn a_slow_scroll_is_not_undone_by_the_layouts_between() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("elm", Reveal::Start);
    window.frame();
    let top = window.top();
    for _ in 0..10 {
        window.send(Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -0.4 },
        }));
    }
    let by = window.top() - top;
    assert!((3.0..=5.0).contains(&by), "{by}");
}

// A search hides the longest items, then every item of the second column, then
// all there are. In rooms of every width the stage is the same, and so is the
// width of each column.
#[test]
fn a_search_changes_no_stage_and_no_columns_width() {
    let mut app = App::new(Holds::TextBox);
    let renderer = renderer();
    let widths = |app: &App, room: Size| {
        let shown = app.view().shown(&renderer, room);
        let columns: Vec<_> = shown
            .boxes()
            .into_iter()
            .filter(|(path, _)| {
                path.rsplit('/')
                    .next()
                    .is_some_and(|name| name.starts_with("column-"))
            })
            .map(|(path, bounds)| (path, bounds.x, bounds.width))
            .collect();
        (shown.stage(), columns)
    };
    let rooms: Vec<_> = (30..100_u8)
        .map(|tens| Size::new(f32::from(tens) * 10.0, 420.0))
        .collect();
    let whole: Vec<_> = rooms.iter().map(|room| widths(&app, *room)).collect();
    assert!(whole.iter().any(|(stage, _)| *stage == Some(0)));
    assert!(whole.iter().any(|(stage, _)| *stage == Some(1)));
    let trees: Vec<_> = app
        .woods
        .iter()
        .flat_map(|(_, trees)| trees.iter().map(|(tree, _)| *tree))
        .collect();
    for hidden in [
        &["pine", "larch", "ash", "rowan"],
        &trees[5..],
        &trees[..5],
        &trees[..],
    ] {
        app.hidden = hidden.to_vec();
        for (room, whole) in rooms.iter().zip(&whole) {
            assert_eq!(widths(&app, *room), *whole, "{room:?} without {hidden:?}");
        }
    }
}

// A filter hides the item being read, and is cleared: the item is back where it
// was.
#[test]
fn a_filter_that_is_cleared_finds_the_place() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("willow", Reveal::Start);
    window.frame();
    let top = window.top();
    window.app.hidden = vec!["pine", "willow", "rowan"];
    window.frame();
    assert!(window.seen("cedar").abs() <= 1.0);
    window.app.hidden = vec!["pine", "elm", "larch", "oak", "ash", "willow"];
    window.frame();
    window.app.hidden = Vec::new();
    window.frame();
    assert_eq!(window.top(), top);
}

// A jump asked before the view was ever built is made by the first layout. A
// group comes with its heading. The application is told the groups being read,
// one for each column, and is told only when they change.
#[test]
fn an_application_goes_to_a_group_and_is_told_which_is_read() {
    let mut app = App::new(Holds::TextBox);
    app.trees.reveal_group("dale");
    let mut window = Window::new(app, ONE);
    assert!(window.top() > 0.0);
    assert!(window.seen("dale").abs() <= 1.0);
    assert_eq!(window.app.trees.groups_in_view(), ["dale".into()]);
    assert_eq!(window.sent.len(), 1);
    window.frame();
    assert_eq!(window.sent.len(), 1, "nothing changed");
    window.app.trees.reveal("elm", Reveal::Start);
    window.frame();
    assert_eq!(window.app.trees.groups_in_view(), ["hill".into()]);
    window.resize(TWO);
    assert_eq!(window.app.trees.groups_in_view().len(), 2);
    // Scrolled with the wheel, the message goes with the event itself.
    window.resize(ONE);
    window.sent.clear();
    window.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -5000.0 },
    }));
    window.frame();
    assert_eq!(window.app.trees.groups_in_view(), ["bank".into()]);
    assert!(!window.sent.is_empty());
}

// An application's message is sent between threads, and what a list sends is in
// one.
#[test]
fn what_a_list_sends_can_go_between_threads() {
    fn can_go<T: Clone + Send + Sync + 'static>() {}
    can_go::<ListAction>();
}

// The keys of these trees and the ids of these woods are written in the code.
// The same texts worked out while it runs find them.
#[test]
fn an_item_and_a_group_are_found_by_a_name_that_was_worked_out() {
    let mut window = Window::new(App::new(Holds::TextBox), ONE);
    window.app.trees.reveal("willow".to_owned(), Reveal::Start);
    window.frame();
    assert!(window.top() > 100.0 && window.seen("willow").abs() <= 1.0);
    window.app.trees.reveal_group("dale".to_owned());
    window.frame();
    assert!(window.top() > 100.0 && window.seen("dale").abs() <= 1.0);
    let list = window.app.list();
    let beside = ColumnWidth::between(measures::BESIDE, measures::TREES);
    let two = list.in_two_columns("shore".to_owned(), beside);
    let shown = stages([] as [Part<'_, Message>; 0], two).shown(&window.renderer, TWO);
    let columns = |(path, _): &(String, Rectangle)| path.ends_with("column-2");
    assert!(shown.boxes().iter().any(columns));
}

// The last wood is gone to, and the list ends before it can come to the top. It
// is the one being read, as the entry that was pressed says, until the reader
// scrolls.
#[test]
fn a_group_gone_to_is_being_read_until_the_reader_moves_away() {
    let mut app = App::new(Holds::TextBox);
    for (_, trees) in &mut app.woods[1..] {
        trees.truncate(1);
    }
    let mut window = Window::new(app, ONE);
    let read = |window: &Window| window.app.trees.groups_in_view().to_vec();
    for wood in ["bank", "shore"] {
        window.app.trees.reveal_group(wood);
        window.frame();
        assert!(window.seen(wood) > 10.0, "{wood} is not at the top");
        assert_eq!(read(&window), [wood.into()]);
        window.resize(WHOLE);
        window.resize(ONE);
        assert_eq!(read(&window), [wood.into()]);
    }
    window.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: 5000.0 },
    }));
    window.frame();
    assert_eq!(read(&window), ["hill".into()]);
}

// The page that scrolls whole has a search box above its trees. Going to the
// top brings that into view, where going to the first wood does not.
#[test]
fn the_very_top_is_the_pages() {
    let mut window = Window::new(App::new(Holds::TextBox), WHOLE);
    window.app.trees.reveal_group("hill");
    window.frame();
    assert!(window.top() > 10.0);
    window.app.trees.to_top();
    window.frame();
    assert_eq!(window.top(), 0.0);
}

// What a list can say wrongly is reported: an item that does not fit its
// column, a key or an id given twice, and a state that two lists show.
#[test]
fn the_mistakes_of_a_list_are_reported() {
    let renderer = renderer();
    let room = Size::new(800.0, 600.0);
    let state = ListState::new();
    let trees = |state: &ListState, trees: &[(&'static str, f32)]| {
        list(state, Message::Trees).groups([Group::new(Kind::SettingsSection, "wood").items(
            trees.to_vec(),
            |(tree, _)| *tree,
            |(_, width)| block(width, 20.0),
        )])
    };
    let alone = ColumnWidth::between(measures::ALONE, measures::TREES);
    let found = |view: View<'_, Message>| {
        let found = view.problems(&renderer, room).into_iter();
        found
            .map(|problem| (problem.part, problem.mistake))
            .collect::<Vec<_>>()
    };
    let one = |list: List<'_, Message>| {
        let trees = list.in_one_column(alone).named("trees");
        found(stages([] as [Part<'_, Message>; 0], trees))
    };
    assert_eq!(one(trees(&state, &[("pine", 240.0)])), []);
    assert_eq!(
        one(trees(&state, &[("pine", 240.0), ("elm", 260.0)])),
        [(
            "trees/columns/column-1/wood/elm".to_owned(),
            Mistake::WiderThanItsColumn {
                least: 240.0,
                needs: 260.0
            }
        )]
    );
    // An item that is a word needs what is seen of it, where the card that the list is
    // in has room for the rest of its box
    let look = crate::button::ButtonLook::Tertiary;
    let mut label = String::from("Fell the elm");
    let box_of = |label: &str| crate::button::label_width(look, &[label], None, false);
    while box_of(&label) <= 250.0 {
        label.push('i');
    }
    let whole = box_of(&label);
    assert!(whole < 240.0 + look.inset(), "{whole}");
    let in_a = |kind: Kind| {
        let state = ListState::new();
        let wood = Group::new(Kind::GroupRelated, "wood").items(
            ["elm"],
            |tree| *tree,
            |_| {
                Part::from(ActionButton::tertiary(
                    label.clone(),
                    Message::Typed(String::new()),
                ))
            },
        );
        let list = list(&state, Message::Trees).groups([wood]);
        let list = frame(kind, list.in_one_column(alone).named("trees"));
        found(stages([] as [Part<'_, Message>; 0], list))
    };
    assert_eq!(in_a(Kind::Card), []);
    assert_eq!(in_a(Kind::SettingsCard).len(), 1);
    let again = one(trees(&state, &[("pine", 40.0), ("pine", 40.0)]));
    assert!(
        again.contains(&(
            "trees/columns/column-1/wood/pine".to_owned(),
            Mistake::KeyGivenTwice
        )),
        "{again:?}"
    );
    // Also where one of the two is hidden, or both are.
    let hiding = |hidden: &'static [usize]| {
        let trees = [(0, "elm"), (1, "pine"), (2, "pine")];
        let wood = Group::new(Kind::SettingsSection, "wood").items_where(
            trees,
            |(_, tree)| *tree,
            |(at, _)| !hidden.contains(at),
            |_| block(40.0, 20.0),
        );
        one(list(&state, Message::Trees).groups([wood]))
    };
    let at = |part: &str| [(part.to_owned(), Mistake::KeyGivenTwice)];
    assert_eq!(hiding(&[1]), at("trees/columns/column-1/wood/pine"));
    assert_eq!(hiding(&[1, 2]), at("trees"));
    let woods = ["hill", "hill"].map(|wood| {
        let tree = |_: &()| "pine";
        Group::new(Kind::SettingsSection, wood).items([(); 0], tree, |()| block(1.0, 1.0))
    });
    let ids = one(list(&state, Message::Trees).groups(woods));
    assert_eq!(ids, at("trees"), "a group's id");
    // A second column begins at a later group that the list has, shown or hidden.
    let second = |id: &'static str| {
        let hill = Group::new(Kind::SettingsSection, "hill").items(
            ["pine"],
            |tree| *tree,
            |_| block(40.0, 20.0).into_part(),
        );
        let shore = Group::new(Kind::SettingsSection, "shore").items_where(
            ["willow"],
            |tree| *tree,
            |_| false,
            |_| block(40.0, 20.0),
        );
        let trees = list(&state, Message::Trees).groups([hill, shore]);
        let trees = trees.in_two_columns(id, alone).named("trees");
        found(stages([] as [Part<'_, Message>; 0], trees))
    };
    assert_eq!(second("shore"), []);
    let at_none = [("trees".to_owned(), Mistake::SecondColumnAtNoGroup)];
    for id in ["harbour", "hill"] {
        assert_eq!(second(id), at_none, "{id}");
    }
    // A page round a list has the list in it.
    let page = |leaves_out: bool| {
        let trees = trees(&state, &[("pine", 40.0)]);
        let whole = trees.in_a_page(ColumnWidth::up_to(measures::TREES), |columns| {
            let title = Label::new("Trees").into();
            let columns = if leaves_out { None } else { Some(columns) };
            column(Kind::Page, [Some(title), columns].into_iter().flatten())
        });
        found(stages([] as [Part<'_, Message>; 0], whole.named("page")))
    };
    assert_eq!(page(false), []);
    let without = ("page".to_owned(), Mistake::ListNotInItsPage);
    assert_eq!(page(true), [without]);
    let two = |second: &ListState| {
        let pine = [("pine", 40.0)];
        let list = |state, name: &'static str| trees(state, &pine).in_one_column(alone).named(name);
        found(stages(
            [] as [Part<'_, Message>; 0],
            row(
                Kind::GroupSeparate,
                [list(&state, "left"), list(second, "right")],
            ),
        ))
    };
    assert_eq!(two(&ListState::new()), []);
    assert_eq!(two(&state), [("right".to_owned(), Mistake::ListShownTwice)]);
}

// A list in a list is reported wherever it stands in the outer one: in an
// item, as the item itself, or in a group's heading. What it says of its keys,
// and what the outer says of its own, is not mixed.
#[test]
fn a_list_in_a_list_is_reported_and_kept_apart() {
    let (outer, inner) = (ListState::new(), ListState::new());
    let alone = ColumnWidth::between(measures::ALONE, measures::TREES);
    let up_to = ColumnWidth::up_to(measures::TREES);
    let block = || block(40.0, 200.0).into_part();
    let within = || {
        let tides = Group::new(Kind::SettingsSection, "tides").items(
            ["ebb", "flood", "pine"],
            |tide| *tide,
            |_| block(),
        );
        let list = list(&inner, Message::Trees).groups([tides]);
        list.in_one_column(up_to).up_to(Extent::lines(4))
    };
    let shows = |at: &str| {
        let harbour = match at {
            "in an item" => column(Kind::GroupRelated, [within().named("inner")]),
            "as an item" => within().into_part(),
            _ => block(),
        };
        let heading = if at == "in a heading" {
            column(Kind::GroupRelated, [within().named("inner")])
        } else {
            Label::new("wood").into()
        };
        // Pine is an item of each list, once.
        let wood = Group::new(Kind::SettingsSection, "wood")
            .heading(heading)
            .items(
                ["elm", "harbour", "pine"],
                |tree| *tree,
                move |tree| match tree {
                    "harbour" => harbour.clone(),
                    _ => block(),
                },
            );
        let outer = list(&outer, Message::Trees).groups([wood]);
        stages(
            [] as [Part<'_, Message>; 0],
            outer.in_one_column(alone).named("trees"),
        )
    };
    let renderer = renderer();
    let room = Size::new(600.0, 300.0);
    for (at, named) in [
        ("nowhere", None),
        ("in an item", Some("wood/harbour/inner")),
        ("as an item", Some("wood/harbour")),
        ("in a heading", Some("wood/inner")),
    ] {
        let found = shows(at).problems(&renderer, room).into_iter();
        let found: Vec<_> = found.map(|found| (found.part, found.mistake)).collect();
        let expected = named.map(|name| {
            let part = format!("trees/columns/column-1/{name}");
            (part, Mistake::ListInAList)
        });
        assert_eq!(found, Vec::from_iter(expected), "{at}");
    }
    // The inner one's column is not the outer's, which its page leaves out.
    let hill = Group::new(Kind::SettingsSection, "hill");
    let hill = hill.items(["elm"], |tree| *tree, |_| block());
    let page = list(&outer, Message::Trees)
        .groups([hill])
        .in_a_page(up_to, |_| {
            column(Kind::Page, [within().named("inner")]).named("page")
        });
    let found = stages([] as [Part<'_, Message>; 0], page.named("trees"));
    let found = found.problems(&renderer, room).into_iter();
    let found: Vec<_> = found.map(|found| (found.part, found.mistake)).collect();
    let expected = [
        ("trees/page/inner".to_owned(), Mistake::ListInAList),
        ("trees".to_owned(), Mistake::ListNotInItsPage),
    ];
    assert_eq!(found, expected);
}

// The boxes of a list are those of its own items that are shown: one of a list
// in it is not found, nor one whose part the layout hides.
#[test]
fn only_an_item_of_the_list_that_is_shown_is_gone_to() {
    let (mut outer, inner) = (ListState::new(), ListState::new());
    let view = |outer: &ListState| {
        let tides = Group::new(Kind::SettingsSection, "tides").items(
            ["ebb", "flood"],
            |tide| *tide,
            |_| block(40.0, 200.0).into_part(),
        );
        let within = list(&inner, Message::Trees)
            .groups([tides])
            .in_one_column(ColumnWidth::up_to(measures::TREES))
            .up_to(Extent::lines(4));
        let gone = crate::layout::child(|_| cosmic::widget::Space::new().height(20).into());
        let gone = part::unconverted(gone.hidden_when(|_| true));
        let hill = Group::new(Kind::SettingsSection, "hill").items(
            ["pine", "elm"],
            |tree| *tree,
            |_| block(40.0, 300.0).into_part(),
        );
        let shore = Group::new(Kind::SettingsSection, "shore")
            .heading(column(Kind::GroupRelated, [within.named("inner")]))
            .items(
                ["willow", "gone", "cedar"],
                |tree| *tree,
                move |tree| match tree {
                    "gone" => gone.clone(),
                    _ => block(40.0, 300.0).into_part(),
                },
            );
        let trees = list(outer, Message::Trees).groups([hill, shore]);
        let alone = ColumnWidth::between(measures::ALONE, measures::TREES);
        stages(
            [] as [Part<'_, Message>; 0],
            trees.in_one_column(alone).named("trees"),
        )
    };
    let mut window = Mounted::new(ONE);
    let mut top = |outer: &ListState| {
        let shown = || view(outer).into();
        window.frame(&shown, Instant::now());
        let mut read = Scrolls::default();
        window.operate(&shown, &mut read);
        read.found.last().expect("the list scrolls").y
    };
    outer.reveal("elm", Reveal::Start);
    let elm = top(&outer);
    assert!(elm > 200.0, "{elm}");
    for key in ["flood", "gone"] {
        outer.reveal(key, Reveal::Start);
        assert_eq!(top(&outer), elm, "{key}");
    }
    outer.reveal("willow", Reveal::Start);
    assert!(top(&outer) > elm);
}

// An item is kept under what no other item and nothing in one can be taken for.
#[test]
fn no_two_items_are_kept_under_one_key() {
    let (here, there) = (ListState::new(), ListState::new());
    let kept = |state: &ListState, key: &'static str| {
        crate::list_state::ItemOf::for_test(state, key.into()).kept_under()
    };
    assert_ne!(kept(&here, "pine"), kept(&there, "pine"));
    // The strip `b` in the item `a`, and an item `a/b`.
    assert_ne!(format!("{}/b", kept(&here, "a")), kept(&here, "a/b"));
}

// What a page adds under the columns is in the list's scroller, under two of
// them as under one.
#[test]
fn a_line_under_two_columns_scrolls_with_them() {
    let app = App::new(Holds::Strip);
    let beside = ColumnWidth::between(measures::BESIDE, measures::TREES);
    for (columns, number) in [(beside.in_two("shore"), 2), (beside.into(), 1)] {
        let page = app.list().in_a_page(columns, |columns| {
            let line = Label::new("Every tree there is").named("line");
            column(Kind::GroupSeparate, [columns, line])
        });
        let found = super::part_tests::part_boxes(
            &page.grows().named("page"),
            Level::Preferred,
            &renderer(),
            Size::new(760.0, 200.0),
        );
        let of = |path: &str| super::part_tests::named(&found, path);
        let columns = found.iter().filter(|(path, _)| {
            path.rsplit('/')
                .next()
                .is_some_and(|name| name.starts_with("column-"))
        });
        assert_eq!(columns.count(), number);
        assert!(of("page/line").y > of("page/columns").height);
        assert_eq!(of("page").height, 200.0);
    }
}
