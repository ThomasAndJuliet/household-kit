// SPDX-License-Identifier: GPL-3.0-only

//! A menu among the other things that a window shows over its view: a dialog
//! of the toolkit's, which comes, goes and changes its size while a menu is
//! open, and a tooltip of the toolkit's. A menu is over everything the window
//! shows, and has each event first (`popup::OpenChain`).

use super::fixture::Mounted;
use super::*;
use crate::forward::InChild;
use crate::layout::{Alignment, AnchorCandidate, PresentationRequest, Side};
use crate::menu::{Menu, MenuItem};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::widget as native;
use cosmic::iced::{Color, Point};
use cosmic::widget::popover;
use std::time::Instant;

const ROOM: Size = Size::new(600.0, 500.0);
/// What the tooltip is filled with: nothing else in the window is
const TIP: [u8; 4] = [255, 0, 0, 255];

/// What the window shows. Its view has a row with a menu at the top; the
/// dialog, with its top-left corner at `CORNER`, has another.
#[derive(Clone, Copy, Default)]
struct Shown {
    /// The dialog is there, and this is above its row
    dialog: Option<f32>,
    /// The dialog's row has left it
    without_row: bool,
    /// The row in the view, or the dialog's, has a tooltip
    tip: Option<&'static str>,
    /// The dialog is at the top of the window instead, where the menu of the
    /// view's row is, and is filled with the colour of the tooltip
    covering: bool,
}

const CORNER: Point = Point::new(20.0, 200.0);

/// What a dialog holds. It says of each press on it, and of each key, that it
/// heard it, unless something in it took it.
struct Hearing(Element<'static, String>);

impl Widget<String, Theme, Renderer> for Hearing {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.0)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.0));
    }
    fn size(&self) -> Size<Length> {
        self.0.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.0.as_widget_mut();
        content.layout_in(&mut tree.children, renderer, limits)
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let (content, tree) = (self.0.as_widget(), &tree.children[0]);
        content.draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, String>,
        viewport: &Rectangle,
    ) {
        let (content, tree) = (self.0.as_widget_mut(), &mut tree.children[0]);
        content.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        let heard = match event {
            Event::Mouse(mouse::Event::ButtonPressed(_)) => cursor.is_over(layout.bounds()),
            Event::Keyboard(_) => true,
            _ => false,
        };
        if heard && !shell.is_event_captured() {
            shell.publish("the dialog heard it".to_owned());
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, String, Theme, Renderer>> {
        let (content, tree) = (self.0.as_widget_mut(), &mut tree.children[0]);
        content.overlay(tree, layout, renderer, viewport, translation)
    }
}

/// `content` on a ground of the tooltip's colour
fn on_red(content: impl Into<Element<'static, String>>) -> Element<'static, String> {
    let red = |_: &Theme| native::container::background(Color::from_rgb(1.0, 0.0, 0.0));
    native::container(content)
        .class(cosmic::theme::Container::custom(red))
        .into()
}

/// The row `name`, 300 wide and 40 high, whose menu says its name
fn row(name: &'static str, tip: Option<&'static str>) -> Element<'static, String> {
    let menu = ["Copy", "Rename"].map(|word| MenuItem::new(word, format!("{word} {name}")));
    let menu = menu.into_iter().fold(Menu::new(), Menu::item);
    let mut inside: Element<'_, String> = native::space().width(300).height(40).into();
    if tip == Some(name) {
        let ground = on_red(native::space().width(60).height(20));
        let position = native::tooltip::Position::Bottom;
        inside = native::Tooltip::new(inside, ground, position).into();
    }
    crate::window::context_menu(name, menu, inside)
}

fn view(shown: Shown) -> impl Fn() -> Element<'static, String> {
    move || {
        let whole = native::space().width(Length::Fill).height(Length::Fill);
        let over: Element<'_, String> = match shown.dialog {
            None => whole.into(),
            Some(above) => {
                let mut content = vec![native::space().width(300).height(above).into()];
                if !shown.without_row {
                    content.push(row("dialog", shown.tip));
                }
                let content = Element::new(Hearing(native::column(content).into()));
                let (corner, content) = match shown.covering {
                    true => (Point::new(250.0, 0.0), on_red(content)),
                    false => (CORNER, content),
                };
                popover(whole)
                    .position(popover::Position::Point(corner))
                    .popup(content)
                    .into()
            }
        };
        native::stack(vec![row("view", shown.tip), over]).into()
    }
}

fn open(window: &Mounted) -> Option<Id> {
    window.open_menu()
}

/// A right press on the row whose top-left corner is `corner`, at its end:
/// the menu is then beside the row and covers little of it
fn ask(window: &mut Mounted, shown: Shown, corner: Point) {
    let at = corner + Vector::new(290.0, 10.0);
    window.press(&view(shown), at, mouse::Button::Right);
}

/// While a menu of the view is open a dialog comes and goes: the menu is open
/// throughout, where it was, and acts on its row
#[test]
fn a_menu_of_the_view_stays_as_a_dialog_comes_and_goes() {
    let mut window = Mounted::new(ROOM);
    let without = Shown::default();
    ask(&mut window, without, Point::ORIGIN);
    let card = window.menu_card().expect("the menu is open");
    for dialog in [Some(10.0), Some(60.0), None] {
        let shown = Shown { dialog, ..without };
        for _ in 0..2 {
            window.frame(&view(shown), Instant::now());
            assert_eq!(open(&window), Some(Id::new("view")), "{dialog:?}");
            assert_eq!(window.menu_card(), Some(card), "{dialog:?}");
        }
    }
    let copy = window.menu_row("Copy").expect("the row Copy").center();
    let sent = window.press(&view(without), copy, mouse::Button::Left);
    assert_eq!(sent, ["Copy view"]);
    assert_eq!(open(&window), None);
}

/// A window where the menu of the view's row was opened, and then a dialog came
/// where the menu is, and what it now shows
fn menu_then_dialog() -> (Mounted, Shown) {
    let mut window = Mounted::new(ROOM);
    ask(&mut window, Shown::default(), Point::ORIGIN);
    let covered = Shown {
        dialog: Some(200.0),
        covering: true,
        ..Shown::default()
    };
    window.frame(&view(covered), Instant::now());
    (window, covered)
}

/// A dialog that comes over an open menu of the view is drawn under it
#[test]
fn an_open_menu_is_drawn_over_a_dialog_that_comes_after_it() {
    let (mut window, covered) = menu_then_dialog();
    let card = window.menu_card().expect("the menu is open");
    let drawn = window.drawn(&view(covered));
    let pixel = |at: Point| {
        let first = (at.y as usize * ROOM.width as usize + at.x as usize) * 4;
        drawn[first..first + 4].to_vec()
    };
    let below = Point::new(card.center_x(), 190.0);
    assert!(card.y + card.height < below.y, "{card:?}");
    assert_eq!(pixel(below), TIP, "the dialog is there");
    let inside = [card.position() + Vector::new(12.0, 12.0), card.center()];
    for at in inside {
        assert_ne!(pixel(at), TIP, "the menu is over it at {at:?}");
    }
}

/// An open menu of the view has each key before a dialog over the view, and the
/// dialog does not hear of what the menu takes
#[test]
fn the_keys_of_an_open_menu_are_not_the_dialogs_too() {
    const HEARD: &str = "the dialog heard it";
    let keys = [Named::ArrowDown, Named::Enter, Named::Escape];
    let heard = keys.map(|key| {
        let (mut window, covered) = menu_then_dialog();
        // Enter is for the row that an arrow has gone to
        if key == Named::Enter {
            window.key(&view(covered), Named::ArrowDown);
        }
        let sent = window.key(&view(covered), key);
        let chose = sent.iter().any(|sent| sent.ends_with(" view"));
        assert_eq!(chose, key == Named::Enter, "{sent:?}");
        assert_eq!(open(&window).is_some(), key == Named::ArrowDown);
        sent.iter().any(|sent| sent == HEARD)
    });
    assert_eq!(heard, [false; 3], "{keys:?}");
    // With no menu open they are the dialog's
    let (mut window, covered) = menu_then_dialog();
    window.key(&view(covered), Named::Escape);
    assert_eq!(window.key(&view(covered), Named::Escape), [HEARD]);
}

/// While a menu is open, a press beside its card is the menu's: it closes the
/// menu, and what is there does not hear it, be it a dialog. But a press on
/// something else that has a menu opens that one, also where a tooltip of the
/// toolkit's is shown over the layer it is in.
#[test]
fn a_press_on_a_dialog_closes_a_menu_of_the_view_or_opens_the_dialogs() {
    let in_row = CORNER + Vector::new(20.0, 10.0);
    for tip in [None, Some("view"), Some("dialog")] {
        let shown = Shown {
            dialog: Some(0.0),
            tip,
            ..Shown::default()
        };
        let mut window = Mounted::new(ROOM);
        ask(&mut window, shown, Point::ORIGIN);
        assert_eq!(open(&window), Some(Id::new("view")), "{tip:?}");
        let sent = window.press(&view(shown), in_row, mouse::Button::Left);
        assert_eq!((sent.len(), open(&window)), (0, None), "{tip:?}");
        let sent = window.press(&view(shown), in_row, mouse::Button::Left);
        assert_eq!(sent, ["the dialog heard it"], "{tip:?}");
        ask(&mut window, shown, Point::ORIGIN);
        let sent = window.press(&view(shown), in_row, mouse::Button::Right);
        assert!(sent.is_empty(), "{tip:?}: {sent:?}");
        assert_eq!(open(&window), Some(Id::new("dialog")), "{tip:?}");
        // And once more on the same row, for a menu at the pointer
        let further = in_row - Vector::new(15.0, 0.0);
        window.press(&view(shown), further, mouse::Button::Right);
        assert_eq!(open(&window), Some(Id::new("dialog")), "{tip:?}");
        // The row does not start at the window's corner, and the card is at
        // the pointer to the pixel, not at that place in the window's corner
        let card = window.menu_card().expect("it is open there");
        assert_eq!(card.x, further.x, "{tip:?}: {card:?}");
        assert!((card.y - further.y).abs() <= 1.0, "{tip:?}: {card:?}");
    }
}

/// A dialog's menu goes with its row as the dialog changes its size, in the
/// first view in which that is so
#[test]
fn a_menu_in_a_dialog_follows_its_row_as_the_dialog_changes_its_size() {
    let mut window = Mounted::new(ROOM);
    let shown = |above| Shown {
        dialog: Some(above),
        ..Shown::default()
    };
    ask(&mut window, shown(10.0), CORNER + Vector::new(0.0, 10.0));
    let before = window.menu_card().expect("the menu is open");
    window.frame(&view(shown(50.0)), Instant::now());
    let after = window.menu_card().expect("it is open still");
    assert_eq!(after, before + Vector::new(0.0, 40.0));
    let copy = window.menu_row("Copy").expect("the row Copy").center();
    let sent = window.press(&view(shown(50.0)), copy, mouse::Button::Left);
    assert_eq!(sent, ["Copy dialog"]);
}

/// A menu whose row leaves the dialog closes, and so does one whose dialog
/// closes. Nothing is sent, and the window's own menus open as ever.
#[test]
fn a_menu_in_a_dialog_closes_with_its_row_or_its_dialog() {
    let there = Shown {
        dialog: Some(10.0),
        ..Shown::default()
    };
    let without_row = Shown {
        without_row: true,
        ..there
    };
    for after in [without_row, Shown::default()] {
        let mut window = Mounted::new(ROOM);
        ask(&mut window, there, CORNER + Vector::new(0.0, 10.0));
        assert_eq!(open(&window), Some(Id::new("dialog")));
        let sent = window.frame(&view(after), Instant::now());
        assert!(sent.is_empty());
        assert_eq!(open(&window), None);
        window.frame(&view(after), Instant::now());
        assert_eq!(window.menu_card(), None);
        ask(&mut window, after, Point::ORIGIN);
        assert_eq!(open(&window), Some(Id::new("view")));
    }
}

/// A tooltip of the toolkit's is shown while a menu is open, whether it is in
/// the layer of the menu's row or in the one under that. The menu is there
/// still, and a press on a row of it acts once.
#[test]
fn a_tooltip_of_the_toolkits_leaves_an_open_menu_as_it_is() {
    let rows = [
        ("view", Point::ORIGIN),
        ("dialog", CORNER + Vector::new(0.0, 10.0)),
    ];
    for (tip, tipped) in rows {
        let shown = Shown {
            dialog: Some(10.0),
            tip: Some(tip),
            ..Shown::default()
        };
        let mut window = Mounted::new(ROOM);
        ask(&mut window, shown, CORNER + Vector::new(0.0, 10.0));
        let card = window.menu_card().expect("the menu is open");
        // Onto the row with the tooltip, away from the menu's card
        window.point(&view(shown), tipped + Vector::new(100.0, 10.0));
        let drawn = window.drawn(&view(shown));
        assert!(drawn.chunks(4).any(|pixel| pixel == TIP), "shown, {tip}");
        assert_eq!(open(&window), Some(Id::new("dialog")), "{tip}");
        assert_eq!(window.menu_card(), Some(card), "{tip}");
        let copy = window.menu_row("Copy").expect("the row Copy").center();
        let sent = window.press(&view(shown), copy, mouse::Button::Left);
        assert_eq!(sent, ["Copy dialog"], "{tip}");
        assert_eq!(open(&window), None, "{tip}");
    }
}

/// Escape closes the menu of a dialog and nothing else: the menu has the key
/// before the dialog
#[test]
fn escape_closes_the_menu_and_leaves_the_dialog() {
    let shown = Shown {
        dialog: Some(10.0),
        ..Shown::default()
    };
    let mut window = Mounted::new(ROOM);
    ask(&mut window, shown, CORNER + Vector::new(0.0, 10.0));
    window.key(&view(shown), Named::Escape);
    assert_eq!(open(&window), None);
    ask(&mut window, shown, CORNER + Vector::new(0.0, 10.0));
    assert_eq!(open(&window), Some(Id::new("dialog")), "it is there still");
}

/// A tip on something in a dialog shows as one in the view does, with no menu
/// open, and is let go when the dialog closes under the pointer
#[test]
fn a_tip_in_a_dialog_shows_while_no_menu_is_open() {
    let view = |dialog: bool, tipped: &'static str| {
        move || -> Element<'static, String> {
            let below = AnchorCandidate::new(Side::Below, Alignment::StartBounded);
            let box_of = |name: &'static str| -> Element<'static, String> {
                let target = native::space().width(300).height(40);
                if name != tipped {
                    return target.into();
                }
                let normal = PresentationRequest::default();
                let words = "Tide tables".to_owned();
                let words = crate::hover_card::text_box(words, normal, normal);
                let words = words.expect("a normal tip is always there");
                crate::window::hover_box(name, target, words, vec![below])
            };
            let whole = native::space().width(Length::Fill).height(Length::Fill);
            let mut over = popover(whole).position(popover::Position::Point(CORNER));
            if dialog {
                over = over.popup(box_of("dialog"));
            }
            native::stack(vec![box_of("view"), over.into()]).into()
        }
    };
    for (tipped, corner) in [("view", Point::ORIGIN), ("dialog", CORNER)] {
        let mut window = Mounted::new(ROOM);
        let there = view(true, tipped);
        window.frame(&there, Instant::now());
        window.point(&there, corner + Vector::new(50.0, 10.0));
        assert_eq!(window.hovered(), Some(Id::new(tipped)));
        window.wait(&there);
        window.frame(&there, Instant::now());
        let informing = window.informing().expect("the tip is shown");
        assert_eq!(informing.position(), corner, "{tipped}");
    }
    let mut window = Mounted::new(ROOM);
    window.frame(&view(true, "dialog"), Instant::now());
    window.point(&view(true, "dialog"), CORNER + Vector::new(50.0, 10.0));
    window.frame(&view(false, "dialog"), Instant::now());
    assert_eq!(window.hovered(), None, "what it was on is gone");
}
