// SPDX-License-Identifier: GPL-3.0-only

//! What takes the focus is seen, in every scroller of the kit's but a list's, which
//! has tests of its own (`view_list_windowed_tests`). The views are mounted, and
//! nothing is drawn.

use super::*;
use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::focus_regions::Group;
use crate::layout::{Level, child};
use crate::list_navigation::Axis;
use crate::menu::{Menu, MenuItem};
use crate::view::{Kind, Leaf, Part, TextEntry, Value, column, row, scroller, sideways, stages};
use crate::window::fixture::{Mounted, blank};
use crate::{segmented_control, tab_strip};
use cosmic::iced::Point;
use cosmic::iced::advanced::widget::{Id, operation};
use cosmic::iced::keyboard::key::Named;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

const ROOM: Size = Size::new(260.0, 200.0);
/// Each control is so large, and there are so many in a row or a column
const CONTROL: Size = Size::new(70.0, 60.0);
const COUNT: usize = 8;

/// A button, or a text box, which a press gives the focus to. Neither has a name
#[derive(Clone, Copy, Debug, PartialEq, Value)]
struct Control {
    is_a_text_box: bool,
}
const BUTTON: Control = Control {
    is_a_text_box: false,
};
const TEXT_BOX: Control = Control {
    is_a_text_box: true,
};

impl<'a> Leaf<'a, ()> for Control {
    fn view(&self, _: Level) -> Element<'a, ()> {
        if self.is_a_text_box {
            cosmic::iced::widget::text_input("", "oak")
                .on_input(|_| ())
                .padding(20)
                .width(CONTROL.width)
                .into()
        } else {
            blank(Id::unique(), CONTROL.width, CONTROL.height, Some(()))
        }
    }
}

fn controls(control: Control) -> Vec<Part<'static, ()>> {
    vec![control.into(); COUNT]
}

type Page = fn(Control) -> Element<'static, ()>;

fn shown(part: impl Into<Part<'static, ()>>) -> Element<'static, ()> {
    stages(Vec::<Part<()>>::new(), part.into()).into()
}

/// Every way that the kit scrolls something, but in a list
const PAGES: [(&str, Page); 4] = [
    ("down", |control| {
        shown(scroller(column(Kind::GroupRelated, controls(control))))
    }),
    ("across", |control| {
        shown(sideways(row(Kind::GroupRelated, controls(control))))
    }),
    // The last stage of a view has more in it than there is room for
    ("a view with too little room", |control| {
        shown(column(Kind::GroupRelated, controls(control)))
    }),
    ("across, on its own", |control| {
        let controls = (0..COUNT).map(|_| control.view(Level::Preferred));
        horizontal_scroll(widget::row::with_children(controls).spacing(8).into())
    }),
];

/// Where the control that has the focus is seen, and how the scrollers stand
#[derive(Debug, Default)]
struct Seen {
    /// Where it is, as far as was gone through
    at: Option<Rectangle>,
    inside: Option<Rectangle>,
    /// A scroller round it does not show all of it
    is_cut: bool,
    /// How far each scroller is moved, one in another first
    moved: Vec<Vector>,
    /// The bounds of the scroller that was gone through last
    view: Rectangle,
}

leaves_the_focus!(Seen);
impl LeavesTheFocus for Seen {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let before = self.at.take();
        operate(self);
        self.inside = self.at;
        self.at = self.at.or(before);
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, has_focus: bool) {
        if has_focus {
            self.at = Some(bounds);
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        moved: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.moved.push(moved);
        self.view = bounds;
        if let Some(at) = self.inside {
            let at = at - moved;
            let past = |start: f32, length: f32, view: f32, page: f32| {
                start < view - 0.5 || start + length > view + page + 0.5
            };
            self.is_cut |= past(at.x, at.width, bounds.x, bounds.width)
                || past(at.y, at.height, bounds.y, bounds.height);
            self.at = Some(at);
        }
    }
}

struct App<V> {
    window: Mounted,
    view: V,
}

impl<V: Fn() -> Element<'static, ()>> App<V> {
    fn new(view: V) -> Self {
        let window = Mounted::new(ROOM);
        let mut app = Self { window, view };
        app.frame();
        app
    }
    fn frame(&mut self) {
        self.window.frame(&self.view, Instant::now());
    }
    fn tab(&mut self, back: bool) {
        self.window.tab(&self.view, back);
        self.frame();
    }
    fn seen(&mut self) -> Seen {
        let mut seen = Seen::default();
        self.window.operate(&self.view, &mut seen);
        seen
    }
    /// The wheel is turned over the page, which goes down or across by `by`
    fn wheel(&mut self, by: f32) {
        self.wheel_at(Point::new(20.0, 20.0), by);
    }
    fn wheel_at(&mut self, at: Point, by: f32) {
        self.window.point(&self.view, at);
        let before = self.seen().moved;
        for delta in [(0.0, -by), (-by, 0.0)] {
            let (x, y) = delta;
            let delta = mouse::ScrollDelta::Pixels { x, y };
            let wheel = Event::Mouse(mouse::Event::WheelScrolled { delta });
            if self.seen().moved == before {
                self.window.send(&self.view, &[wheel]);
            }
        }
        self.frame();
        assert_ne!(self.seen().moved, before, "it scrolls");
    }
}

/// Tab goes to each control and back again, and each is seen whole. The view moves
/// for one that is not, and by no more than it needs: it ends where the control ends,
/// or begins where that begins
#[test]
fn what_tab_goes_to_is_seen() {
    for (page, view) in PAGES {
        for control in [BUTTON, TEXT_BOX] {
            let mut app = App::new(move || view(control));
            for back in [false, true] {
                let mut times = 0;
                for step in 0..COUNT - usize::from(back) {
                    let before = app.seen().moved;
                    app.tab(back);
                    let seen = app.seen();
                    let at = seen.at.expect("a control has the focus");
                    assert!(!seen.is_cut, "{page}, {step}, {back}: {seen:?}");
                    if seen.moved == before {
                        continue;
                    }
                    times += 1;
                    let view = seen.view;
                    let edges = if back {
                        [at.x - view.x, at.y - view.y]
                    } else {
                        [
                            at.x + at.width - view.x - view.width,
                            at.y + at.height - view.y - view.height,
                        ]
                    };
                    let is_nearest = edges.iter().any(|edge| edge.abs() <= 1.0);
                    assert!(is_nearest, "{page}, {step}, {back}: {seen:?}");
                }
                assert!((2..COUNT).contains(&times), "{page}, {back}: {times}");
            }
        }
    }
}

/// A text box that is cut by the view's edge is pressed and has the focus. Nothing
/// moves under the pointer
#[test]
fn a_press_moves_nothing() {
    for (page, view) in PAGES {
        let mut app = App::new(move || view(TEXT_BOX));
        app.wheel(15.0);
        let before = app.seen().moved;
        let at = Point::new(8.0, 8.0);
        app.window.press(&app.view, at, mouse::Button::Left);
        app.frame();
        let seen = app.seen();
        assert!(seen.at.is_some() && seen.is_cut, "{page}: {seen:?}");
        assert_eq!(seen.moved, before, "{page}");
    }
}

/// What is typed is seen. A text box that was cut as it was pressed, or that a person
/// scrolled away from since, comes into view with the next letter, and also with one that
/// an input method gives. A key that is no letter of its moves nothing
#[test]
fn what_is_typed_is_seen() {
    use cosmic::iced::advanced::input_method;
    use cosmic::iced::keyboard::{Event::KeyPressed, Key};
    let typed: &'static crate::ShortTextBox =
        Box::leak(Box::new(crate::ShortTextBox::starting_with("oak")));
    let mut app = App::new(move || {
        let boxes = (0..COUNT).map(|_| Part::from(TextEntry::new(typed, |_| ())));
        shown(scroller(column(Kind::GroupRelated, boxes)))
    });
    app.wheel(15.0);
    let at = Point::new(100.0, 4.0);
    app.window.press(&app.view, at, mouse::Button::Left);
    app.frame();
    assert!(app.seen().is_cut, "a press moves nothing");
    app.window.key(&app.view, Named::F5);
    app.frame();
    assert!(app.seen().is_cut, "the key is not the box's");
    let mut letter = crate::window::fixture::key_down(Named::F5);
    if let Event::Keyboard(KeyPressed {
        key,
        modified_key,
        text,
        ..
    }) = &mut letter
    {
        *key = Key::Character("s".into());
        modified_key.clone_from(key);
        *text = Some("s".into());
    }
    let given = Event::InputMethod(input_method::Event::Commit("s".into()));
    for event in [letter, given] {
        assert_eq!(app.window.send(&app.view, &[event]).len(), 1);
        app.frame();
        let seen = app.seen();
        assert!(seen.at.is_some() && !seen.is_cut, "{seen:?}");
        app.wheel(80.0);
        assert!(app.seen().is_cut, "scrolled away from");
    }
}

/// A person scrolls away from the control that has the focus and presses a key that
/// is not for it. The page stays where it is, view after view. It does also while a
/// menu is opened and closed, by a key or by a press beside it. The next Tab is a move
/// of the focus and shows where it went
#[test]
fn a_person_who_scrolls_away_is_left_alone() {
    for (page, view) in PAGES {
        for by_key in [true, false] {
            let garden = move || -> Element<'static, ()> {
                let menu = Menu::new().item(MenuItem::new("Water", ()));
                let page = widget::container(view(BUTTON))
                    .width(ROOM.width)
                    .height(ROOM.height);
                crate::window::context_menu("garden", menu, page)
            };
            let mut app = App::new(garden);
            app.tab(false);
            app.wheel(200.0);
            let away = app.seen().moved;
            app.window.key(&app.view, Named::F5);
            app.frame();
            let seen = app.seen();
            assert!(seen.is_cut, "{page}: the first has the focus still");
            assert_eq!(seen.moved, away, "{page}: a key");

            let middle = Point::new(130.0, 30.0);
            (app.window).press(&app.view, middle, mouse::Button::Right);
            assert!(app.window.open_menu().is_some());
            assert_eq!(app.seen().moved, away, "{page}: a menu is open");
            if by_key {
                app.window.key(&app.view, Named::Escape);
            } else {
                let beside = Point::new(5.0, 195.0);
                (app.window).press(&app.view, beside, mouse::Button::Left);
            }
            app.frame();
            assert!(app.window.open_menu().is_none());
            let seen = app.seen();
            assert!(seen.at.is_some() && seen.is_cut, "{page}, {by_key}");
            assert_eq!(seen.moved, away, "{page}, {by_key}: it is closed");

            app.tab(false);
            assert!(!app.seen().is_cut, "{page}, {by_key}: and on");
        }
    }
}

/// The page is left with a press that takes the focus away, and scrolled. The control
/// that is gone back to is shown, though it is the one that had the focus last
#[test]
fn what_is_gone_back_to_is_shown_again() {
    for (page, view) in PAGES {
        let mut app = App::new(move || view(BUTTON));
        app.tab(false);
        (app.window).press(&app.view, Point::new(255.0, 1.0), mouse::Button::Left);
        assert!(app.seen().at.is_none(), "{page}: the press took the focus");
        app.wheel(200.0);
        app.tab(false);
        let seen = app.seen();
        assert!(!seen.is_cut, "{page}: {seen:?}");
    }
}

/// Rows that scroll across in a page that scrolls down. Each does its own part, so a
/// control that is out of sight in both is seen; and a row that is not gone to stays
#[test]
fn a_control_in_a_scroller_in_a_scroller_is_seen() {
    let across = || sideways(row(Kind::GroupRelated, controls(BUTTON)));
    let view = move || {
        let rows: Vec<Part<()>> = (0..4).map(|_| across().into()).collect();
        shown(scroller(column(Kind::GroupRelated, rows)))
    };
    let mut app = App::new(view);
    let moved = |app: &mut App<_>| -> (Vec<f32>, f32) {
        let mut moved = app.seen().moved;
        let page = moved.pop().expect("the page");
        (moved.iter().map(|by| by.x).collect(), page.y)
    };
    for at in 0..4 * COUNT {
        app.tab(false);
        let seen = app.seen();
        assert!(seen.at.is_some() && !seen.is_cut, "{at}: {seen:?}");
    }
    let (rows, page) = moved(&mut app);
    assert!(rows.iter().all(|by| *by > 100.0) && page > 50.0);
    // Back from the last row's first control to the third row's last, which is seen
    // in its row as it was left, and out of sight in the page
    for _ in 0..COUNT {
        app.tab(true);
        assert!(!app.seen().is_cut);
    }
    let (after, _) = moved(&mut app);
    assert_eq!(after[..3], rows[..3], "no other row moved");
    assert_eq!(after[3], 0.0);
}

/// A tab strip with more tabs than it shows, which scrolls by itself, beside
/// something wide in a page that scrolls across
fn a_strip_in_a_page() -> Element<'static, ()> {
    #[derive(Clone, Copy, PartialEq, Value)]
    struct Strip;
    impl<'a> Leaf<'a, ()> for Strip {
        fn view(&self, _: Level) -> Element<'a, ()> {
            let ids: Vec<_> = (0..12).map(tab_strip::TabId).collect();
            let model = tab_strip::TabStripModel::new(ids.clone(), ids.first().copied());
            let tabs = ids.into_iter().map(|id| tab_strip::Tab {
                id,
                title: Rc::new(|_| child(|_| widget::text("A long oak").into())),
                icon: None,
                identity: None,
                action: String::new(),
                preview: None,
                on_select: (),
                on_close: None,
            });
            let strip = tab_strip::TabStrip::new("woods", &model, tabs.collect(), (), ());
            widget::container(strip.view()).width(240).into()
        }
    }
    let wide = std::iter::repeat_n(BUTTON.into(), COUNT);
    let parts = std::iter::once(Strip.into()).chain(wide);
    shown(sideways(row(Kind::GroupRelated, parts)))
}

/// End and Home go to a tab that is out of sight in the strip. The strip moves its
/// tabs, and the page, in which all of the strip is seen, stays
#[test]
fn a_page_stays_while_a_strip_in_it_moves_its_tabs() {
    let mut app = App::new(a_strip_in_a_page);
    app.tab(false);
    let first = app.seen().at.expect("the first tab has the focus");
    for (key, is_first) in [(Named::End, false), (Named::Home, true)] {
        app.window.key(&app.view, key);
        app.frame();
        app.frame();
        let seen = app.seen();
        let at = seen.at.expect("a tab has the focus");
        assert!(at.x >= 0.0 && at.x + at.width <= 240.0, "{key:?}: {seen:?}");
        assert_eq!(at == first, is_first, "{key:?}: {seen:?}");
        assert!(
            seen.moved.iter().all(|by| *by == Vector::ZERO),
            "{key:?}: {seen:?}"
        );
    }
}

/// A person goes to a choice, or to a button of a group, and scrolls away. What had
/// the focus goes, and its neighbour has it. Nobody went there, so the page stays,
/// however often it is drawn. The window's regions ask who has the focus at each event
#[test]
fn a_page_stays_when_what_had_the_focus_goes() {
    let choices = |count: usize| {
        let choice = |at: usize| segmented_control::Choice {
            label: at.to_string(),
            icon: None,
            message: Some(()),
            tip: None,
        };
        segmented_control::view(
            (0..count).map(choice).collect(),
            Some(count - 1),
            None,
            false,
        )
    };
    let buttons = |count: usize| {
        let names = ["oak", "elm"].into_iter().take(count);
        let buttons = names.map(|name| blank(Id::new(name), 70.0, 30.0, Some(())));
        widget::row::with_children(buttons).into()
    };
    type Parts = fn(usize) -> Element<'static, ()>;
    let groups: [(&str, Parts); 2] = [("choices", choices), ("buttons", buttons)];
    for (which, group) in groups {
        let count = Rc::new(Cell::new(2));
        let shown = count.clone();
        let view = move || {
            let below = (0..COUNT).map(|_| BUTTON.view(Level::Preferred));
            let parts = std::iter::once(group(shown.get())).chain(below);
            let page = widget::scrollable(widget::column::with_children(parts))
                .width(ROOM.width)
                .height(ROOM.height);
            let names = vec![Id::new("oak"), Id::new("elm")];
            let editor = Id::new("an editor that is not there");
            let groups = vec![Group::new(Axis::Horizontal, names)];
            crate::window::focus_regions(Follows::new(page.into()), editor, groups)
        };
        let mut app = App::new(view);
        app.tab(false);
        if which == "buttons" {
            app.window.key(&app.view, Named::ArrowRight);
        }
        let had = app.seen().at.expect("the last of the group has it");
        assert!(had.x > 10.0, "{which}: {had:?}");
        app.wheel(200.0);
        let away = app.seen().moved;
        count.set(1);
        for _ in 0..3 {
            app.frame();
        }
        let seen = app.seen();
        let at = seen.at.expect("the neighbour has it");
        assert!(at.x < had.x && seen.is_cut, "{which}: {seen:?}");
        assert_eq!(seen.moved, away, "{which}");
    }
}

/// A menu with more rows than the window has room for shows the row that the arrows
/// go to, down to the last and round to the first
#[test]
fn the_row_of_a_long_menu_that_an_arrow_goes_to_is_seen() {
    let view = || -> Element<'static, ()> {
        let rows = (1..=8).map(|bed| MenuItem::new(format!("Bed {bed}"), ()));
        let whole = widget::space().width(ROOM.width).height(ROOM.height);
        crate::window::context_menu("garden", rows.fold(Menu::new(), Menu::item), whole)
    };
    let mut app = App::new(view);
    let at = Point::new(20.0, 20.0);
    app.window.press(&app.view, at, mouse::Button::Right);
    let first = app.seen().moved;
    for row in 0..8 {
        app.window.key(&app.view, Named::ArrowDown);
        let seen = app.seen();
        assert!(seen.at.is_some() && !seen.is_cut, "{row}: {seen:?}");
    }
    assert_ne!(app.seen().moved, first, "it scrolls");
    app.window.key(&app.view, Named::ArrowDown);
    let seen = app.seen();
    assert!(seen.at.is_some() && !seen.is_cut, "{seen:?}");
    assert_eq!(seen.moved, first);
    // The wheel takes the last row out of view, and End goes to it again
    app.window.key(&app.view, Named::End);
    let last = app.seen().moved;
    app.wheel_at(Point::new(60.0, 100.0), -200.0);
    assert!(app.seen().is_cut);
    app.window.key(&app.view, Named::End);
    let seen = app.seen();
    assert!(seen.at.is_some() && !seen.is_cut, "{seen:?}");
    assert_eq!(seen.moved, last);
}

/// A dropdown that a key opens begins at the option that is chosen, which is seen
/// however far down the list it is
#[test]
fn the_chosen_option_of_a_long_dropdown_is_seen_as_it_opens() {
    let view = || -> Element<'static, ()> {
        let beds = (1..=8).map(|bed| crate::view::Choice::new(bed, format!("Bed {bed}")));
        crate::dropdown::Dropdown::new(beds, &8, |_| ()).element("bed")
    };
    let mut app = App::new(view);
    app.tab(false);
    app.window.key(&app.view, Named::Enter);
    app.frame();
    assert!(app.window.open_menu().is_some());
    let seen = app.seen();
    assert!(seen.at.is_some() && !seen.is_cut, "{seen:?}");
}
