// SPDX-License-Identifier: GPL-3.0-only
//! The user-content tab strip's rules: the pure ones on the geometry and the
//! model, and the strip itself under a window through the native runtime.

use super::*;
use crate::focus::FocusProbe;
use crate::menu::MenuItem;
use crate::menu_surface::{row_id, row_key};
use crate::popup::{FrozenClock, INFORMATION_DELAY, Panel};
use crate::test_renderer::renderer;
use crate::window::{MenuPlace, UiEvent, WindowAction, WindowUi};
use cosmic::iced::event;
use cosmic::iced::keyboard::{self, key::Named};
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::widget as native;
use cosmic::iced::window as native_window;
use std::time::Instant;

#[test]
fn inserting_a_tab_icon_does_not_leave_the_old_title_tree_under_it() {
    let view = |with_icon| -> Element<'static, ()> {
        let mut parts = Vec::new();
        if with_icon {
            parts.push(widget::icon::from_name("folder-symbolic").icon().into());
        }
        parts.push(Element::new(Emphasis {
            normal: widget::text("Tab").into(),
            strong: widget::text("Tab").into(),
            minimum: 20.0,
            selected: with_icon,
            hovered: Rc::new(Cell::new(false)),
        }));
        widget::row::with_children(parts).into()
    };

    let mut tree = Tree::new(view(false).as_widget());
    assert_eq!(tree.children[0].children.len(), 2);

    tree.diff(view(true).as_widget_mut());
    assert!(
        tree.children[0].children.is_empty(),
        "the icon inherited the old title trees"
    );
    assert_eq!(tree.children[1].children.len(), 2);

    tree.diff(view(false).as_widget_mut());
    assert_eq!(tree.children.len(), 1);
    assert_eq!(tree.children[0].children.len(), 2);
}

// --- Pure rules -------------------------------------------------------------

#[test]
fn centring_is_as_far_as_the_ends_permit() {
    // total 1000 in a 300 viewport: the offset ranges over 0..=700
    assert_eq!(geometry::centre(450.0, 550.0, 1000.0, 300.0), 350.0);
    assert_eq!(
        geometry::centre(0.0, 100.0, 1000.0, 300.0),
        0.0,
        "start end"
    );
    assert_eq!(
        geometry::centre(900.0, 1000.0, 1000.0, 300.0),
        700.0,
        "far end"
    );
    assert_eq!(geometry::centre(0.0, 100.0, 200.0, 300.0), 0.0, "all fit");
}

#[test]
fn revealing_moves_only_enough() {
    // visible 100..400
    assert_eq!(
        geometry::reveal(100.0, 150.0, 250.0, 1000.0, 300.0),
        100.0,
        "already in"
    );
    assert_eq!(
        geometry::reveal(100.0, 380.0, 480.0, 1000.0, 300.0),
        180.0,
        "end flush"
    );
    assert_eq!(
        geometry::reveal(100.0, 30.0, 130.0, 1000.0, 300.0),
        30.0,
        "start flush"
    );
}

#[test]
fn a_gap_is_filled_from_the_end_without_recentring() {
    // Scrolled to the far end of 1000; 100 is closed: the strip slides back
    // by the gap and not further
    assert_eq!(geometry::clamp(700.0, 900.0, 300.0), 600.0);
    assert_eq!(
        geometry::clamp(300.0, 900.0, 300.0),
        300.0,
        "mid strip stays"
    );
}

#[test]
fn hidden_tabs_are_those_wholly_out_of_view() {
    let spans: Vec<(f32, f32)> = (0..10).map(|i| (i as f32 * 100.0, 100.0)).collect();
    // Viewing 250..550: tabs 0, 1 wholly left; 5 partly in (500..600); 6.. right
    assert_eq!(geometry::hidden(&spans, 250.0, 300.0), (2, 6));
    assert_eq!(geometry::hidden(&spans, 0.0, 300.0), (0, 3));
}

fn ids(n: u64) -> Vec<TabId> {
    (0..n).map(TabId).collect()
}

#[test]
fn closing_an_unselected_tab_keeps_the_selection() {
    let mut model = TabStripModel::new(ids(5), Some(TabId(2)));
    assert_eq!(model.close(TabId(0)), Some(TabId(2)));
    assert_eq!(model.close(TabId(4)), Some(TabId(2)));
    assert_eq!(model.order(), &[TabId(1), TabId(2), TabId(3)]);
}

#[test]
fn closing_the_selected_tab_selects_its_right_neighbour_else_its_left() {
    let mut model = TabStripModel::new(ids(4), Some(TabId(1)));
    assert_eq!(model.close(TabId(1)), Some(TabId(2)), "right neighbour");
    model.select_visible(TabId(3));
    assert_eq!(
        model.close(TabId(3)),
        Some(TabId(2)),
        "none right: the left"
    );
    assert_eq!(model.close(TabId(2)), Some(TabId(0)));
    assert_eq!(
        model.close(TabId(0)),
        None,
        "an empty group has no selection"
    );
    assert!(model.order().is_empty());
}

#[test]
fn selection_and_overflow_never_reorder_the_sequence() {
    let mut model = TabStripModel::new(ids(6), Some(TabId(0)));
    model.select_visible(TabId(4));
    model.choose_hidden(TabId(5));
    model.step(-1);
    assert_eq!(model.order(), ids(6).as_slice());
    model.reorder(TabId(5), 0);
    assert_eq!(
        model.order()[0],
        TabId(5),
        "only an explicit reorder moves one"
    );
    assert_eq!(model.selected(), Some(TabId(4)));
}

// --- The strip under a window -----------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Root {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Select(TabId),
    Close(TabId),
    Choose(TabId),
    Reorder(TabId, usize),
    Lift(TabId),
}

/// What an application puts round a tab: it begins a gesture of its own from a
/// press on the tab, and hears of the press after the tab
struct Lift<'a> {
    tab: TabId,
    content: Element<'a, Message>,
}

impl Widget<Message, Theme, Renderer> for Lift<'_> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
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
        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let down = mouse::Event::ButtonPressed(mouse::Button::Left);
        if *event == Event::Mouse(down) && is_held(tree) {
            shell.publish(Message::Lift(self.tab));
        }
    }
}

type Ev = UiEvent<Root, Message>;
const NS: &str = "tabs";

fn title<'a>(text: String, strong: bool) -> Child<'a, Message> {
    engine::child(move |_| {
        // In the strip's style for a title, and its emphasised fellow
        let style = if strong {
            TextStyle::InterfaceEmphasised
        } else {
            TITLE
        };
        style.text(text.clone()).into()
    })
}

fn label(tab: TabId) -> String {
    match tab.0 {
        // One character: wants less than the minimum
        1 => "a".into(),
        // Exactly seven zeros: the minimum itself
        2 => "0000000".into(),
        n => format!("Tab {n}"),
    }
}

fn item(tab: TabId) -> MenuItem<Ev> {
    MenuItem {
        label: label(tab),
        message: UiEvent::Application(Message::Choose(tab)),
        icon: None,
        shortcut: None,
        mark: None,
        disabled_reason: None,
        destructive: false,
        detail: None,
        copy: None,
    }
}

fn panels<'w>(window: &'w WindowUi<Root>, model: &TabStripModel) -> Vec<Panel<'w, Ev>> {
    use crate::layout::Side;
    let Some(request) = window.chain() else {
        return Vec::new();
    };
    let root = *request.root();
    let side = if root == Root::Left {
        Overflow::Left
    } else {
        Overflow::Right
    };
    request.menu_panels(
        model.overflow_menu(side, item),
        format!("{root:?}"),
        TabStrip::<Message, Root>::overflow_id(NS, side),
        MenuPlace::Beside {
            side: Side::Below,
            width: None,
        },
    )
}

fn view<'w>(window: &'w WindowUi<Root>, model: &'w TabStripModel) -> Element<'w, Ev> {
    let tabs = model
        .order()
        .iter()
        .map(|&id| Tab {
            id,
            title: Rc::new(move |strong| title(label(id), strong)),
            icon: None,
            identity: None,
            action: format!("Show {}", label(id)),
            preview: Some(engine::child(|_| native::text("preview").into())),
            on_select: Message::Select(id),
            on_close: Some(Message::Close(id)),
        })
        .collect();
    let strip = TabStrip::new(NS, model, tabs, Root::Left, Root::Right)
        .on_reorder(Message::Reorder)
        .decorate(|tab, content| {
            let menu = Menu::new().item(MenuItem::new("Close", Message::Close(tab)));
            let content = crate::window::context_menu(format!("menu {}", tab.0), menu, content);
            Element::new(Lift { tab, content })
        })
        .view();
    window
        .mount(strip, panels(window, model), |message| message)
        .into()
}

struct App {
    /// The delay before information shows passes only as the test says
    clock: FrozenClock,
    window: WindowUi<Root>,
    model: TabStripModel,
    size: Size,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    /// The tabs that an application began a gesture from
    lifted: Vec<TabId>,
    /// Whether anything took the last event sent
    sent: event::Status,
}

impl App {
    fn new(tabs: u64, width: f32) -> Self {
        let renderer = renderer();
        let window = WindowUi::new(crate::window::fixture::icon);
        window.set_focused_for_tests(true);
        let mut app = Self {
            clock: FrozenClock::new(),
            window,
            model: TabStripModel::new(ids(tabs), Some(TabId(0))),
            size: Size::new(width, 600.0),
            renderer,
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            lifted: Vec::new(),
            sent: event::Status::Ignored,
        };
        app.frame();
        app
    }

    fn send(&mut self, events: &[Event]) {
        let mut published = Vec::new();
        {
            let root = view(&self.window, &self.model);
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
                    let _: &WindowAction<Root> = &action;
                    self.window.apply(action);
                }
                UiEvent::Application(Message::Select(tab)) => self.model.select_visible(tab),
                UiEvent::Application(Message::Close(tab)) => {
                    self.model.close(tab);
                }
                UiEvent::Application(Message::Choose(tab)) => self.model.choose_hidden(tab),
                UiEvent::Application(Message::Reorder(tab, to)) => self.model.reorder(tab, to),
                UiEvent::Application(Message::Lift(tab)) => self.lifted.push(tab),
            }
        }
    }

    /// Run an operation (a focus, say) on the window's current tree
    fn operate(&mut self, operation: &mut dyn cosmic::iced::advanced::widget::Operation) {
        let root = view(&self.window, &self.model);
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, self.size, cache, &mut self.renderer);
        ui.operate(&self.renderer, operation);
        self.cache = Some(ui.into_cache());
        self.frame();
    }

    fn press_key(&mut self, key: cosmic::iced::keyboard::Key) {
        use cosmic::iced::keyboard;
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        });
        self.send(&[event]);
        self.frame();
    }

    /// Press the key `named` with `modifiers` and say whether anything took it
    fn taken(&mut self, named: Named, modifiers: keyboard::Modifiers) -> bool {
        let key = keyboard::Key::Named(named);
        self.send(&[crate::switch_tests::key(key, modifiers, false)]);
        let taken = self.sent == event::Status::Captured;
        self.frame();
        taken
    }

    /// Go on to the next stop as Tab does, or `back`
    fn tab_on(&mut self, back: bool) {
        use cosmic::iced::advanced::widget::operation::{Outcome, focusable};
        let mut step: Box<dyn Operation> = match back {
            true => Box::new(focusable::focus_previous()),
            false => Box::new(focusable::focus_next()),
        };
        loop {
            self.operate(&mut *step);
            match step.finish() {
                Outcome::Chain(next) => step = next,
                Outcome::None | Outcome::Some(()) => break,
            }
        }
    }

    /// The stops of the window, and the one that has the focus
    fn stops(&mut self) -> (Vec<Id>, Option<Id>) {
        let mut probe = FocusProbe::default();
        self.operate(&mut probe);
        (probe.ids, probe.focused)
    }

    fn frame(&mut self) {
        for _ in 0..2 {
            self.send(&[Event::Window(native_window::Event::RedrawRequested(
                Instant::now(),
            ))]);
        }
    }

    /// Let the information delay pass
    fn wait(&mut self) {
        self.clock.pass(INFORMATION_DELAY);
        self.frame();
    }

    fn visible(&self, id: &Id) -> Option<Rectangle> {
        self.window.anchors().visible(id)
    }

    fn tab(&self, tab: u64) -> Option<Rectangle> {
        self.visible(&TabStrip::<Message, Root>::tab_id(NS, TabId(tab)))
    }

    /// The viewport the tabs show through: between the two overflow buttons
    fn lane(&self) -> (f32, f32) {
        // Only the button with something to open is a source; both are as wide
        let button = [Overflow::Left, Overflow::Right]
            .into_iter()
            .find_map(|side| self.visible(&TabStrip::<Message, Root>::overflow_id(NS, side)));
        button.map_or((0.0, self.size.width), |b| {
            (b.width, self.size.width - b.width)
        })
    }

    fn fully_visible(&self, tab: u64) -> bool {
        let (start, end) = self.lane();
        self.tab(tab)
            .is_some_and(|b| b.x >= start - 0.5 && b.x + b.width <= end + 0.5)
    }

    fn point(&mut self, at: Point) {
        self.cursor = mouse::Cursor::Available(at);
        self.send(&[Event::Mouse(mouse::Event::CursorMoved { position: at })]);
        self.frame();
    }

    fn click_at(&mut self, at: Point) {
        self.point(at);
        self.send(&[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        self.send(&[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))]);
        self.frame();
    }

    /// Where the tab's title is, away from its close control
    fn title_point(&self, tab: u64) -> Point {
        let b = self.tab(tab).expect("tab shown");
        Point::new(b.x + 14.0, b.y + b.height / 2.0)
    }

    fn open(&mut self, side: Overflow) {
        let button = self
            .visible(&TabStrip::<Message, Root>::overflow_id(NS, side))
            .expect("overflow button shown");
        self.click_at(button.center());
    }

    fn rows_in_menu_order(&self, root: Root, tabs: &[TabId]) -> Vec<f32> {
        tabs.iter()
            .map(|tab| {
                self.visible(&menu_row_for(root, *tab))
                    .expect("row shown")
                    .y
            })
            .collect()
    }
}

/// Many tabs in a window far narrower than all of them
const NARROW: f32 = 420.0;

#[test]
fn a_title_has_at_least_seven_characters_of_room() {
    let app = App::new(4, 900.0);
    let (short, seven) = (app.tab(1).unwrap(), app.tab(2).unwrap());
    let ch = TextStyle::Interface.width_of("0");
    assert!(
        short.width >= ch * 7.0 + 20.0,
        "a one-character title still gets seven characters: {short:?}"
    );
    assert!(
        (short.width - seven.width).abs() < 0.5,
        "exactly the minimum for both: {short:?} {seven:?}"
    );
}

#[test]
fn tabs_that_do_not_fit_show_overflow_buttons_and_the_rest_do_not() {
    let wide = App::new(4, 900.0);
    assert!(
        wide.visible(&TabStrip::<Message, Root>::overflow_id(NS, Overflow::Left))
            .is_none()
    );
    let narrow = App::new(12, NARROW);
    assert!(
        narrow
            .visible(&TabStrip::<Message, Root>::overflow_id(NS, Overflow::Right))
            .is_some()
    );
    assert!(narrow.tab(0).is_some());
}

#[test]
fn a_press_on_a_visible_tab_selects_it_and_leaves_the_strip_where_it_is() {
    let mut app = App::new(12, NARROW);
    let before: Vec<_> = (0..4).map(|i| app.tab(i)).collect();
    assert!(app.fully_visible(2));
    app.click_at(app.title_point(2));
    assert_eq!(app.model.selected(), Some(TabId(2)));
    let after: Vec<_> = (0..4).map(|i| app.tab(i)).collect();
    assert_eq!(before, after, "the strip is stationary");
    // And back, on a partly visible tab at the edge, still no movement
    let edge = (0..12).find(|&i| app.tab(i).is_some() && !app.fully_visible(i));
    if let Some(edge) = edge {
        let before = app.tab(0);
        app.click_at(app.title_point(edge).min_x_in(app.lane()));
        assert_eq!(app.tab(0), before);
    }
}

trait InLane {
    fn min_x_in(self, lane: (f32, f32)) -> Self;
}
impl InLane for Point {
    fn min_x_in(mut self, lane: (f32, f32)) -> Self {
        self.x = self.x.clamp(lane.0 + 1.0, lane.1 - 1.0);
        self
    }
}

#[test]
fn the_right_menu_lists_hidden_tabs_nearest_first_and_the_left_in_reverse() {
    let mut app = App::new(12, NARROW);
    // Scroll away from the start: choose tab 8 from the right menu
    let right = app.model.hidden(Overflow::Right);
    assert!(right.len() >= 4, "{right:?}");
    assert_eq!(right, {
        let mut sorted = right.clone();
        sorted.sort_by_key(|t| t.0);
        sorted
    });
    assert_eq!(
        right[0].0 as usize + right.len(),
        12,
        "the tail of the strip"
    );
    app.open(Overflow::Right);
    let ys = app.rows_in_menu_order(Root::Right, &right);
    assert!(
        ys.windows(2).all(|w| w[0] < w[1]),
        "nearest first, then further right: {ys:?}"
    );
    // Choose a far one, so that there are hidden tabs on the left
    let far = *right.last().unwrap();
    app.click_at(
        app.visible(&menu_row_for(Root::Right, far))
            .unwrap()
            .center(),
    );
    assert_eq!(app.model.selected(), Some(far));
    let left = app.model.hidden(Overflow::Left);
    assert!(left.len() >= 2, "{left:?}");
    assert!(
        left.windows(2).all(|w| w[0].0 > w[1].0),
        "reverse strip order, nearest first: {left:?}"
    );
    app.open(Overflow::Left);
    let ys = app.rows_in_menu_order(Root::Left, &left);
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "nearest first: {ys:?}");
    assert_eq!(app.model.order(), ids(12).as_slice(), "never reordered");
}

fn menu_row_for(root: Root, tab: TabId) -> Id {
    row_id(&format!("{root:?}"), &[], row_key(&label(tab), false, 0))
}

#[test]
fn choosing_a_hidden_tab_recentres_on_it() {
    let mut app = App::new(12, NARROW);
    let target = TabId(6);
    assert!(app.model.hidden(Overflow::Right).contains(&target));
    app.open(Overflow::Right);
    app.click_at(
        app.visible(&menu_row_for(Root::Right, target))
            .unwrap()
            .center(),
    );
    assert_eq!(app.model.selected(), Some(target));
    let (start, end) = app.lane();
    let tab = app.tab(6).expect("shown");
    let drift = (tab.x + tab.width / 2.0 - (start + end) / 2.0).abs();
    assert!(
        drift < 1.0,
        "centred in the strip: {tab:?} in {start}..{end}"
    );
}

#[test]
fn choosing_a_tab_near_the_end_centres_as_far_as_the_end_permits() {
    let mut app = App::new(12, NARROW);
    app.open(Overflow::Right);
    app.click_at(
        app.visible(&menu_row_for(Root::Right, TabId(11)))
            .unwrap()
            .center(),
    );
    let (_, end) = app.lane();
    let tab = app.tab(11).unwrap();
    assert!(
        (tab.x + tab.width - end).abs() < 1.0,
        "the last tab is flush with the end: {tab:?} {end}"
    );
    assert!(app.model.hidden(Overflow::Right).is_empty());
}

#[test]
fn keyboard_stepping_moves_only_enough_to_show_the_selection() {
    let mut app = App::new(12, NARROW);
    let mut last = 0;
    while app.fully_visible(last + 1) {
        last += 1;
    }
    let first_before = app.tab(0).unwrap().x;
    app.model.step((last + 1) as isize);
    app.frame();
    let step = app.model.selected().unwrap();
    assert!(app.fully_visible(step.0), "revealed");
    let (_, end) = app.lane();
    let tab = app.tab(step.0).unwrap();
    assert!(
        (tab.x + tab.width - end).abs() < 1.0,
        "flush with the edge, no further"
    );
    assert!(app.tab(0).unwrap().x < first_before, "moved");
    // One step back in view: no movement at all
    let before = app.tab(step.0).unwrap();
    app.model.step(-1);
    app.frame();
    assert_eq!(app.tab(step.0), Some(before), "already in view: stationary");
}

#[test]
fn shrinking_the_window_keeps_the_selection_in_view() {
    let mut app = App::new(12, 900.0);
    app.model.select_visible(TabId(5));
    app.frame();
    assert!(app.fully_visible(5));
    app.size = Size::new(NARROW, 600.0);
    app.frame();
    assert!(app.fully_visible(5), "still shown after the resize");
    app.size = Size::new(260.0, 600.0);
    app.frame();
    assert!(app.fully_visible(5), "and again");
}

#[test]
fn closing_in_a_scrolled_strip_fills_the_gap_and_keeps_the_selection() {
    let mut app = App::new(12, NARROW);
    app.open(Overflow::Right);
    app.click_at(
        app.visible(&menu_row_for(Root::Right, TabId(11)))
            .unwrap()
            .center(),
    );
    let (_, end) = app.lane();
    // Close an unselected visible tab: selection stays, the end stays full
    let victim = TabId(9);
    app.model.close(victim);
    app.frame();
    assert_eq!(app.model.selected(), Some(TabId(11)));
    let last = app.tab(11).unwrap();
    assert!(
        (last.x + last.width - end).abs() < 1.0,
        "no empty space at the end"
    );
    // Closing the selected last tab selects the left neighbour (no right one)
    app.model.close(TabId(11));
    app.frame();
    assert_eq!(app.model.selected(), Some(TabId(10)));
    assert!(app.fully_visible(10));
}

#[test]
fn a_drag_reorders_within_the_visible_tabs() {
    let mut app = App::new(12, NARROW);
    let from = app.title_point(3);
    let to = app.title_point(0);
    app.point(from);
    app.send(&[Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    app.point(Point::new(from.x - 30.0, from.y));
    app.point(to);
    app.send(&[Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    app.frame();
    assert_eq!(app.model.order()[0], TabId(3));
    assert_eq!(
        app.model.selected(),
        Some(TabId(3)),
        "the tab was gone to as the pointer went down on it"
    );
}

/// A tab is gone to as the pointer goes down on it, once: the release is over
/// the tab and does nothing
#[test]
fn a_tab_is_gone_to_as_the_pointer_goes_down() {
    let mut app = App::new(5, 900.0);
    app.point(app.title_point(2));
    let button = mouse::Button::Left;
    app.send(&[Event::Mouse(mouse::Event::ButtonPressed(button))]);
    assert_eq!(app.model.selected(), Some(TabId(2)));
    app.model.select_visible(TabId(4));
    app.send(&[Event::Mouse(mouse::Event::ButtonReleased(button))]);
    assert_eq!(app.model.selected(), Some(TabId(4)));
}

/// The strip drags what the mouse holds: a pointer that went down beside the tabs,
/// or on a tab's close button, or while a finger was on the tab, drags nothing
#[test]
fn only_a_tab_that_is_held_is_dragged() {
    use cosmic::iced::touch;
    let button = mouse::Button::Left;
    let mut app = App::new(5, 900.0);
    let order = app.model.order().to_vec();
    let (first, last) = (app.title_point(1), app.title_point(4));
    let drag = |app: &mut App, from| {
        app.point(from);
        app.send(&[Event::Mouse(mouse::Event::ButtonPressed(button))]);
        app.point(first);
        app.point(last);
        app.send(&[Event::Mouse(mouse::Event::ButtonReleased(button))]);
        app.frame();
    };
    drag(&mut app, Point::new(first.x, 300.0));
    let tab = app.tab(2).expect("the tab is shown");
    drag(
        &mut app,
        Point::new(tab.x + tab.width - 12.0, tab.center_y()),
    );
    assert_eq!(app.model.order(), order);
    assert_eq!(app.model.selected(), Some(TabId(0)));
    app.point(first);
    let (id, position) = (touch::Finger(1), first);
    app.send(&[Event::Touch(touch::Event::FingerPressed { id, position })]);
    drag(&mut app, first);
    assert_eq!(app.model.order(), order, "the finger was there first");
    assert_eq!(app.lifted, []);
}

/// What an application puts round a tab is told that the mouse holds the tab, and
/// begins its gesture from there; from a press on the tab's close button or
/// beside the tabs it begins none
#[test]
fn a_wrapper_begins_its_gesture_from_a_press_on_the_tab() {
    let mut app = App::new(5, 900.0);
    let tab = app.tab(3).expect("the tab is shown");
    app.click_at(Point::new(tab.x, 300.0));
    app.click_at(app.title_point(3));
    assert_eq!(app.lifted, [TabId(3)]);
    app.click_at(Point::new(tab.x + tab.width - 12.0, tab.center_y()));
    assert_eq!(app.model.order().len(), 4, "closed");
    assert_eq!(app.lifted, [TabId(3)]);
}

/// Assistive technology goes to a tab as a press does
#[cfg(feature = "a11y")]
#[test]
fn a_click_of_assistive_technology_goes_to_a_tab() {
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, TreeId};
    let mut app = App::new(5, 900.0);
    let tab = TabStrip::<Message, Root>::tab_id(NS, TabId(3));
    let request = ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: NodeId(0),
        data: None,
    };
    app.send(&[Event::A11y(tab, request)]);
    assert_eq!(app.model.selected(), Some(TabId(3)));
}

#[test]
fn a_tab_has_one_information_card_anchored_at_it_after_the_delay() {
    let mut app = App::new(12, NARROW);
    let id = TabStrip::<Message, Root>::tab_id(NS, TabId(3));
    app.point(app.title_point(3));
    assert!(
        !app.window.anchors().information_visible(&id),
        "not before the delay"
    );
    app.wait();
    assert!(app.window.anchors().information_visible(&id));
    assert_eq!(app.window.anchors().hovered(), Some(id.clone()));
    let tab = app.tab(3).unwrap();
    let anchor = app
        .window
        .anchors()
        .information_anchor(&id)
        .expect("anchored");
    assert!(
        anchor.x >= tab.x
            && anchor.x + anchor.width <= tab.x + tab.width
            && anchor.y >= tab.y
            && anchor.y + anchor.height <= tab.y + tab.height,
        "the card is anchored within the hovered tab: {anchor:?} in {tab:?}"
    );
    // Moving to another tab hands the one card over; it never stacks
    app.point(app.title_point(2));
    app.wait();
    assert!(
        !app.window.anchors().information_visible(&id),
        "one card at a time"
    );
    assert!(
        app.window
            .anchors()
            .information_visible(&TabStrip::<Message, Root>::tab_id(NS, TabId(2)))
    );
}

#[test]
fn closing_through_the_close_control_publishes_the_close() {
    let mut app = App::new(4, 900.0);
    let tab = app.tab(3).unwrap();
    // The close control is at the tab's end
    app.click_at(Point::new(
        tab.x + tab.width - 12.0,
        tab.y + tab.height / 2.0,
    ));
    assert_eq!(app.model.order().len(), 3, "closed");
    assert_eq!(
        app.model.selected(),
        Some(TabId(0)),
        "unselected: selection kept"
    );
}

/// The id of a tab for the focus
fn name(tab: u64) -> Id {
    TabStrip::<Message, Root>::tab_id(NS, TabId(tab))
}

/// The tabs are one stop, the current one, and no close button is another. Tab
/// and Shift+Tab are not the strip's: they go on from it. By the arrows, Home and
/// End each tab has the focus, and is the one stop then
#[test]
fn the_tabs_are_one_stop() {
    let alone = keyboard::Modifiers::empty();
    let mut app = App::new(5, 900.0);
    app.model.select_visible(TabId(2));
    assert_eq!(app.stops(), (vec![name(2)], None));
    app.tab_on(false);
    assert_eq!(app.stops(), (vec![name(2)], Some(name(2))));
    for modifiers in [alone, keyboard::Modifiers::SHIFT] {
        assert!(!app.taken(Named::Tab, modifiers), "{modifiers:?}");
    }
    for (key, to) in [
        (Named::ArrowRight, 3),
        (Named::ArrowLeft, 2),
        (Named::Home, 0),
        (Named::ArrowLeft, 0),
        (Named::End, 4),
        (Named::ArrowRight, 4),
    ] {
        assert!(app.taken(key, alone));
        assert_eq!(app.stops(), (vec![name(to)], Some(name(to))), "{key:?}");
    }
    assert_eq!(app.model.selected(), Some(TabId(2)), "none was gone to");
}

/// The keys go among all the tabs, and the tab that gets the focus is brought
/// into view: by an arrow, by End, and by Tab where the current tab is out of
/// view. The wheel takes it out of view, and it is the one stop there too
#[test]
fn the_tab_that_gets_the_focus_is_brought_into_view() {
    let alone = keyboard::Modifiers::empty();
    let mut app = App::new(12, NARROW);
    app.tab_on(false);
    for tab in 1..12 {
        app.taken(Named::ArrowRight, alone);
        assert_eq!(app.stops().1, Some(name(tab)));
        assert!(app.fully_visible(tab), "tab {tab}");
    }
    app.taken(Named::Home, alone);
    assert!(app.fully_visible(0));
    app.taken(Named::End, alone);
    assert!(app.fully_visible(11));
    assert_eq!(app.model.selected(), Some(TabId(0)));

    app.point(app.title_point(11));
    let wheel = |app: &mut App, y| {
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y };
        app.send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);
        app.frame();
    };
    wheel(&mut app, 100.0);
    assert!(app.tab(11).is_none(), "scrolled out of view, and it stays");
    let tabs = |app: &mut App| {
        let (mut stops, focused) = app.stops();
        stops.retain(|stop| (0..12).any(|tab| *stop == name(tab)));
        (stops, focused)
    };
    assert_eq!(tabs(&mut app), (vec![name(11)], Some(name(11))));

    let mut app = App::new(12, NARROW);
    app.point(app.title_point(0));
    wheel(&mut app, -100.0);
    assert!(app.tab(0).is_none());
    assert_eq!(tabs(&mut app), (vec![name(0)], None));
    app.tab_on(false);
    app.frame();
    assert_eq!(app.stops().1, Some(name(0)));
    assert!(app.fully_visible(0));
}

/// A tab that has the focus and is closed leaves it to the current tab. One that
/// loses it to a press elsewhere is still there, and the focus goes nowhere
#[test]
fn the_focus_of_a_closed_tab_goes_to_the_current_one() {
    let alone = keyboard::Modifiers::empty();
    let mut app = App::new(5, 900.0);
    app.tab_on(false);
    app.taken(Named::End, alone);
    assert_eq!(app.stops().1, Some(name(4)));
    app.model.close(TabId(4));
    app.frame();
    assert_eq!(app.stops().1, Some(name(0)));

    app.taken(Named::End, alone);
    assert_eq!(app.stops().1, Some(name(3)));
    app.click_at(Point::new(10.0, 300.0));
    app.frame();
    assert_eq!(app.stops(), (vec![name(0)], None));
}

/// A tab's own menu that closes gives the focus back to the tab that had it,
/// though that is not the current one
#[test]
fn a_menu_gives_the_focus_back_to_the_tab_that_had_it() {
    let alone = keyboard::Modifiers::empty();
    let mut app = App::new(12, NARROW);
    app.tab_on(false);
    app.taken(Named::ArrowRight, alone);
    assert_eq!(app.stops().1, Some(name(1)));
    app.point(app.title_point(2));
    for event in [
        mouse::Event::ButtonPressed(mouse::Button::Right),
        mouse::Event::ButtonReleased(mouse::Button::Right),
    ] {
        app.send(&[Event::Mouse(event)]);
    }
    app.frame();
    assert!(app.window.declared().is_some());
    assert_ne!(app.stops().1, Some(name(1)), "the menu has it");
    app.taken(Named::Escape, alone);
    assert!(app.window.declared().is_none());
    assert_eq!(app.stops().1, Some(name(1)));
}

/// The tab that has the focus is scrolled out of view, and the menu of another is
/// opened and closed. The strip stays where it is, whatever closes the menu, and the
/// focus is where it was
#[test]
fn a_menu_does_not_move_a_strip_that_was_scrolled() {
    for by_key in [true, false] {
        let mut app = App::new(12, NARROW);
        app.tab_on(false);
        app.point(app.title_point(0));
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: -100.0 };
        app.send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);
        app.frame();
        let last = app.tab(11);
        assert!(app.tab(0).is_none() && last.is_some(), "it is scrolled");
        app.point(app.title_point(11));
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Right),
            mouse::Event::ButtonReleased(mouse::Button::Right),
        ] {
            app.send(&[Event::Mouse(event)]);
        }
        app.frame();
        assert!(app.window.declared().is_some());
        assert_eq!(app.tab(11), last, "{by_key}: it is open");
        if by_key {
            app.taken(Named::Escape, keyboard::Modifiers::empty());
        } else {
            app.click_at(Point::new(10.0, 500.0));
        }
        app.frame();
        assert!(app.window.declared().is_none());
        assert_eq!(app.stops().1, Some(name(0)), "{by_key}");
        assert_eq!(app.tab(11), last, "{by_key}: it is closed");
    }
}

#[test]
fn tabs_keep_the_tab_bars_measures_equal_widths_and_no_maximum() {
    // COSMIC's tab bar (libcosmic `tab_bar`, as Terminal sets it up): the
    // tabs share the width equally and fill it, 32 high, with no maximum:
    // two tabs in 900 pixels are 450 each
    let two = App::new(2, 900.0);
    let (a, b) = (two.tab(0).unwrap(), two.tab(1).unwrap());
    assert!((a.width - 450.0).abs() < 0.5 && (b.width - 450.0).abs() < 0.5);
    assert!((a.height - 32.0).abs() < 0.5, "{a:?}");
    assert!((b.x - (a.x + a.width)).abs() < 0.5, "no space between tabs");
    let four = App::new(4, 900.0);
    assert!((four.tab(3).unwrap().width - 225.0).abs() < 0.5);
}

#[test]
fn the_wheel_scrolls_an_overflowing_strip_without_selecting() {
    let mut app = App::new(12, NARROW);
    let selected = app.model.selected();
    let first = app.tab(0).unwrap();
    let over = app.title_point(1);
    app.point(over);
    app.send(&[Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 },
    })]);
    app.frame();
    let moved = app.tab(0);
    assert!(
        moved.is_none_or(|b| b.x < first.x - 1.0),
        "the strip scrolled sideways: {first:?} then {moved:?}"
    );
    assert_eq!(app.model.selected(), selected, "scrolling selects nothing");
    // The other way brings it back, to the start and no further
    for _ in 0..4 {
        app.send(&[Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Lines { x: 0.0, y: 5.0 },
        })]);
    }
    app.frame();
    assert_eq!(app.tab(0), Some(first));
    // A strip that fits does not scroll
    let mut fits = App::new(3, 900.0);
    let before = fits.tab(0);
    fits.point(fits.title_point(1));
    fits.send(&[Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
    })]);
    fits.frame();
    assert_eq!(fits.tab(0), before);
}

#[test]
fn left_and_right_move_focus_between_tabs_and_enter_or_space_select() {
    use cosmic::iced::advanced::widget::operation::focusable;
    use cosmic::iced::keyboard::key::Named;
    let mut app = App::new(5, 900.0);
    app.model.select_visible(TabId(1));
    app.operate(&mut focusable::focus::<()>(
        TabStrip::<Message, Root>::tab_id(NS, TabId(1)),
    ));
    app.press_key(cosmic::iced::keyboard::Key::Named(Named::ArrowRight));
    app.press_key(cosmic::iced::keyboard::Key::Named(Named::ArrowRight));
    app.press_key(cosmic::iced::keyboard::Key::Named(Named::Enter));
    assert_eq!(
        app.model.selected(),
        Some(TabId(3)),
        "Right twice from tab 1 focuses tab 3; Enter selects it"
    );
    app.press_key(cosmic::iced::keyboard::Key::Named(Named::ArrowLeft));
    app.press_key(cosmic::iced::keyboard::Key::Character(" ".into()));
    assert_eq!(app.model.selected(), Some(TabId(2)));
    assert_eq!(app.model.order().len(), 5, "no reordering by keys");
}

#[test]
fn an_apps_own_changes_are_taken_and_only_a_selection_that_moved_is_shown() {
    let mut model = TabStripModel::new(ids(6), Some(TabId(0)));
    // What the strip itself selected asks nothing more
    model.select_visible(TabId(2));
    let before = model.seq;
    model.sync(ids(6), Some(TabId(2)));
    assert_eq!(model.seq, before, "no request");
    // A selection made elsewhere is shown
    model.sync(ids(6), Some(TabId(5)));
    assert_eq!(model.seq, before + 1);
    // A tab gone: the order is the app's, the selection kept in it or none
    model.sync(vec![TabId(0), TabId(1)], Some(TabId(5)));
    assert_eq!(model.order(), &[TabId(0), TabId(1)]);
    assert_eq!(model.selected(), None);
}

/// Pin: a tab is 32 high; at its narrowest it is its
/// 16 inset, seven characters, an 8 gap, the 16 close control and 8 at the
/// end; an overflow button is the shared button's Icon square, a control
/// high (32; was 24, a 16 icon in 4 of padding)
#[test]
fn pin_tab_geometry() {
    let app = App::new(20, NARROW);
    let tab = app.tab(0).or_else(|| app.tab(19)).expect("some tab shown");
    assert_eq!(tab.height, 32.0);
    let ch = TextStyle::Interface.width_of("0");
    assert!(
        (tab.width - (ch * 7.0 + 16.0 + 8.0 + 16.0 + 8.0)).abs() < 0.01,
        "narrowest tab: {tab:?}"
    );
    let (start, _) = app.lane();
    assert_eq!(start, 32.0, "the overflow button");
}

/// A height that is no height (not a number, without end, nothing or
/// less) is not taken: the tabs stay a control high, as with none given
#[test]
fn a_height_that_is_none_leaves_the_tabs_a_control_high() {
    let model = TabStripModel::new(Vec::new(), None);
    let strip = || TabStrip::<Message, Root>::new(NS, &model, Vec::new(), Root::Left, Root::Right);
    for height in [f32::NAN, f32::INFINITY, 0.0, -4.0] {
        assert_eq!(strip().tab_height(height).height, None, "{height}");
    }
    assert_eq!(strip().tab_height(40.0).height, Some(40.0));
}

// --- The strip as a leaf of a view (`crate::view`) --------------------------

/// What a tab's title is, in the strip below.
#[derive(Clone, Copy, Hash, PartialEq)]
enum Title {
    /// A short text: "Tab 3".
    Short,
    /// A text far longer than its tab, as a text widget.
    LongText,
    /// Two fixed parts of 150 in a row with 4 between: a title that is a
    /// composition and can be no narrower than 304.
    TwoParts,
    /// A short text, and before it an icon its application made 16 across.
    WithIcons,
}

/// The strip of `model`'s tabs as a leaf that grows, each tab with a close
/// control and no icon, tab 1 with the title `title`.
struct StripLeaf<'a> {
    model: &'a TabStripModel,
    title: Title,
}

impl std::hash::Hash for StripLeaf<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.model.order().hash(state);
        self.title.hash(state);
    }
}

impl<'a> crate::view::Leaf<'a, Message> for StripLeaf<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        const LONG: &str = "A title that is far longer than seven characters";
        let kind = self.title;
        let tabs = self
            .model
            .order()
            .iter()
            .map(|&id| Tab {
                id,
                title: Rc::new(move |strong| match (kind, id.0) {
                    (Title::LongText, 1) => title(LONG.to_owned(), strong),
                    (Title::TwoParts, 1) => engine::row_child(
                        vec![
                            engine::child(|_| native::Space::new().width(150).height(14).into()),
                            engine::child(|_| native::Space::new().width(150).height(14).into()),
                        ],
                        4.0,
                    ),
                    (Title::Short | Title::LongText | Title::TwoParts | Title::WithIcons, _) => {
                        title(label(id), strong)
                    }
                }),
                // As an application that leaves the toolkit's size makes it
                icon: (kind == Title::WithIcons).then(|| {
                    cosmic::widget::icon::from_name("folder-symbolic")
                        .size(16)
                        .icon()
                }),
                identity: None,
                action: String::new(),
                preview: None,
                on_select: Message::Select(id),
                on_close: Some(Message::Close(id)),
            })
            .collect();
        TabStrip::new(NS, self.model, tabs, Root::Left, Root::Right).view()
    }
    fn width(&self) -> crate::view::Width {
        crate::view::Width::Grows
    }
}

/// A body of 200 by 300 under the strip.
#[derive(Hash)]
struct Body;

impl<'a> crate::view::Leaf<'a, Message> for Body {
    fn view(&self, _: Level) -> Element<'a, Message> {
        native::Space::new().width(200).height(300).into()
    }
}

// The tab strip as a leaf of a view of two stages: the strip over a body,
// and the same in a scroller, which is the last stage. What is asserted is
// what the code does, which in two places is not what is wanted: the
// comments there begin `NOT WANTED` and say what would change it.
//
// What a title is today: a layout `Child` the application supplies
// (`Tab::title`), shown with `Child::view` in the room its tab gives it,
// which is never less than seven characters. A title that is one plain
// leaf is its own widget in that room: a text wraps or is cut there. A
// title that is a composition, or a leaf with a decoration or a report,
// is planned in that room, and where it does not fit nothing of it is
// laid out (`Child::view`): the tab is there with no title, and nothing
// of the view knows.
#[test]
fn the_tab_strip_as_a_leaf_of_a_view() {
    use crate::view::{IntoPart, column, scroller, stages};
    let renderer = renderer();
    let model = TabStripModel::new(ids(4), Some(TabId(0)));
    // The stage shown in `width` by `height`, whether it is scrolled by
    // the view, and what the view's problems say there.
    let seen = |title: Title, width: f32, height: f32| {
        let strip = || {
            StripLeaf {
                model: &model,
                title,
            }
            .named("tabs")
        };
        let body = || Body.named("body");
        let view = stages(
            [column(Kind::GroupSeparate, [strip(), body()]).named("whole")],
            scroller(column(Kind::GroupSeparate, [strip(), body()])).named("scrolls"),
        );
        let shown = view.shown(&renderer, Size::new(width, height));
        let said: Vec<String> = view
            .problems(&renderer, Size::new(width, height))
            .iter()
            .map(ToString::to_string)
            .collect();
        (shown.stage(), shown.scrolled(), said)
    };
    // The strip's least width as a leaf is every tab at its least: seven
    // characters, the close control, the insets and the gaps, four times.
    let (inset, gap) = (Kind::Tab.inset().left, Kind::Tab.gap());
    let ch = TextStyle::Interface.width_of("0");
    let around = inset + gap + f32::from(TextStyle::Interface.letter_sized()) + gap;
    let least = 4.0 * (ch * MINIMUM_TITLE_CHARS + around);
    let strip: crate::layout::Child<'_, Message> = StripLeaf {
        model: &model,
        title: Title::Short,
    }
    .named("tabs")
    .into();
    let measured = strip.query(Level::Preferred, &renderer).minimum.width;
    assert!((measured - least).abs() < 0.5, "{measured} {least}");

    // Titles that are texts, short or far too long: the first stage in a
    // high room and the scroller in a low one, down to the strip's least
    // width, with no problem.
    let none: Vec<String> = Vec::new();
    for title in [Title::Short, Title::LongText] {
        for width in [2000.0, 900.0, least + 1.0] {
            assert_eq!(seen(title, width, 600.0), (Some(0), false, none.clone()));
            assert_eq!(seen(title, width, 200.0), (Some(1), false, none.clone()));
        }
        // NOT WANTED, until the strip's lane is a sideways scroller of
        // tabs: below the strip's least width no stage fits, so the view
        // shows its last stage in a scroller of its own and says so. The
        // strip itself
        // needs far less: it shows the tabs that fit and an overflow
        // button at each end. The least width it reports as a leaf is all
        // its tabs', so a view cannot be narrower than its tabs together
        // without being scrolled, and one more tab can do that to a
        // window.
        for width in [least - 1.0, 300.0, 100.0] {
            for height in [600.0, 200.0] {
                assert_eq!(
                    seen(title, width, height),
                    (
                        Some(1),
                        true,
                        vec![
                            "stage 1: `scrolls` in the stage does not fit: the stage is shown \
                             in a scroller"
                                .to_owned()
                        ]
                    )
                );
            }
        }
    }

    // NOT WANTED, until a title is a label that shrinks to seven
    // characters: a title that is a composition and does not fit its
    // tab. It needs 304; its tab gives it the tab's width less the insets,
    // the gaps and the close control, so it fits while the strip has four
    // times that. A little narrower no plan knows of it: the strip's own
    // view shows each title with `Child::view`, which lays out nothing in
    // a room its part does not fit, so the tabs are there with no titles.
    // The stage is chosen by its plan, which is the strip's, and the
    // view's problems say nothing, in a high room as in a low one.
    let fits_from = 4.0 * (304.0 + around);
    for width in [fits_from + 8.0, fits_from - 8.0, 900.0, least + 1.0] {
        assert_eq!(
            seen(Title::TwoParts, width, 600.0),
            (Some(0), false, none.clone())
        );
        assert_eq!(
            seen(Title::TwoParts, width, 200.0),
            (Some(1), false, none.clone())
        );
    }
}

/// A tab's least room is seven characters of the Interface style, which a
/// tab's title is in, and beside them the close control, whose icon is
/// letter-sized beside the title (the size and 2): so it follows the
/// interface size.
#[test]
fn a_tabs_least_room_follows_the_interface_size() {
    use crate::view::IntoPart;
    let renderer = renderer();
    let model = TabStripModel::new(ids(4), Some(TabId(0)));
    let (inset, gap) = (Kind::Tab.inset().left, Kind::Tab.gap());
    let mut leasts = Vec::new();
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let strip: crate::layout::Child<'_, Message> = StripLeaf {
            model: &model,
            title: Title::Short,
        }
        .named("tabs")
        .into();
        let measured = strip.query(Level::Preferred, &renderer).minimum.width;
        let around = inset + gap + (f32::from(size.pixels()) + 2.0) + gap;
        let least = 4.0 * (TextStyle::Interface.width_of("0") * MINIMUM_TITLE_CHARS + around);
        assert!(
            (measured - least).abs() < 0.5,
            "{size:?}: {measured}, not {least}"
        );
        leasts.push(measured);
    }
    assert!(leasts.is_sorted_by(|a, b| a < b), "{leasts:?}");
}

/// A tab's own icon is letter-sized beside its title, whatever size the
/// application made it at: the strip counts a letter-sized icon in the
/// tab's least room and draws the icon at that size, so with icons each
/// tab is wider by the letter size and a gap, at its least and as it
/// prefers, at every interface size.
#[test]
fn a_tabs_icon_is_the_size_the_strip_makes_room_for() {
    use crate::view::IntoPart;
    let renderer = renderer();
    let model = TabStripModel::new(ids(4), Some(TabId(0)));
    let gap = Kind::Tab.gap();
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let measured = |title| {
            let strip: crate::layout::Child<'_, Message> = StripLeaf {
                model: &model,
                title,
            }
            .named("tabs")
            .into();
            strip.query(Level::Preferred, &renderer)
        };
        let (with, without) = (measured(Title::WithIcons), measured(Title::Short));
        let icons = 4.0 * (f32::from(TITLE.letter_sized()) + gap);
        assert_eq!(
            with.minimum.width - without.minimum.width,
            icons,
            "the least room, {size:?}"
        );
        assert_eq!(
            with.preferred.width - without.preferred.width,
            icons,
            "as it prefers, {size:?}"
        );
        // And the icon's own box is that size: with icons, the strip laid
        // out has four more boxes of the letter size square
        let letter_squares = |title| {
            use crate::view::Leaf;
            fn count(node: &cosmic::iced::advanced::layout::Node, side: f32) -> usize {
                usize::from(node.size() == Size::new(side, side))
                    + node
                        .children()
                        .iter()
                        .map(|child| count(child, side))
                        .sum::<usize>()
            }
            let mut strip = StripLeaf {
                model: &model,
                title,
            }
            .view(Level::Preferred);
            let mut tree = Tree::new(strip.as_widget());
            let node = strip.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, Size::new(1600.0, 60.0)),
            );
            count(&node, f32::from(TITLE.letter_sized()))
        };
        assert_eq!(
            letter_squares(Title::WithIcons) - letter_squares(Title::Short),
            4,
            "as laid out, {size:?}"
        );
    }
}
