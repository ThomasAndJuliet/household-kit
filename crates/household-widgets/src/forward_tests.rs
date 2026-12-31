// SPDX-License-Identifier: GPL-3.0-only

//! A wrapper given a tree without its content's is a wrapper with nothing in
//! it: every hook runs, does nothing and gives its neutral answer.

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::Length;
use cosmic::iced::advanced::widget::{Id, Tree};
use cosmic::iced::clipboard::dnd::{self, DndAction, DndDestinationRectangle};
use cosmic::widget::text_context_menu::{TextAction, TextMenuContext, TextMenuTarget};
use cosmic::{Element, Theme};
use std::cell::Cell;
use std::rc::Rc;

/// Content that answers every hook [`InChild`] has with something
#[derive(Default)]
struct Loud {
    /// Drawing answers nothing, so it is counted
    drawn: Rc<Cell<usize>>,
}

const SIZE: Size = Size::new(40.0, 20.0);

impl Widget<(), Theme, cosmic::Renderer> for Loud {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(&mut self, _: &mut Tree, _: &cosmic::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(SIZE)
    }
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        _: &cosmic::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), "loud");
    }
    fn update(
        &mut self,
        _: &mut Tree,
        _: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &cosmic::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, ()>,
        _: &Rectangle,
    ) {
        shell.publish(());
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut cosmic::Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        self.drawn.set(self.drawn.get() + 1);
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
        _: &cosmic::Renderer,
    ) -> mouse::Interaction {
        mouse::Interaction::Grab
    }
    fn overlay<'b>(
        &'b mut self,
        _: &'b mut Tree,
        _: Layout<'b>,
        _: &cosmic::Renderer,
        _: &Rectangle,
        _: Vector,
    ) -> Option<overlay::Element<'b, (), Theme, cosmic::Renderer>> {
        Some(overlay::Element::new(Box::new(Over)))
    }
    fn drag_destinations(
        &self,
        _: &Tree,
        _: Layout<'_>,
        _: &cosmic::Renderer,
        destinations: &mut DndDestinationRectangles,
    ) {
        destinations.push(DndDestinationRectangle {
            id: 1,
            rectangle: dnd::Rectangle {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            mime_types: Vec::new(),
            actions: DndAction::Copy,
            preferred: DndAction::Copy,
        });
    }
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        _: Layout<'_>,
        _: &Tree,
        _: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Node, Role};
        iced_accessibility::A11yTree::leaf(Node::new(Role::Label), Id::unique())
    }
}

/// What [`Loud`] shows over the rest
struct Over;

impl overlay::Overlay<(), Theme, cosmic::Renderer> for Over {
    fn layout(&mut self, _: &cosmic::Renderer, _: Size) -> layout::Node {
        layout::Node::new(SIZE)
    }
    fn draw(
        &self,
        _: &mut cosmic::Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
    ) {
    }
}

/// Counts the texts an operation reaches
#[derive(Default)]
struct Texts(usize);

impl Operation for Texts {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn text(&mut self, _: Option<&Id>, _: Rectangle, _: &str) {
        self.0 += 1;
    }
}

/// What a widget answers its hooks with; the default is the neutral answers
#[derive(Debug, Default, PartialEq)]
struct Answers {
    size: Size,
    texts: usize,
    messages: usize,
    interaction: mouse::Interaction,
    overlay: bool,
    destinations: usize,
    /// Always 0 without the feature `a11y`
    a11y_nodes: usize,
}

/// A wrapper that passes every hook on
struct Wrapper<'a> {
    content: Element<'a, ()>,
}

impl Widget<(), Theme, cosmic::Renderer> for Wrapper<'_> {
    forward_widget!((), Theme, cosmic::Renderer; children, diff, size, layout, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);
}

/// What `widget` answers in `tree`, with every hook run
fn run(widget: &mut dyn Widget<(), Theme, cosmic::Renderer>, tree: &mut Tree) -> Answers {
    let mut renderer = renderer();
    let theme = cosmic::theme::active();
    let viewport = Rectangle::with_size(Size::new(200.0, 200.0));
    let cursor = mouse::Cursor::Available(cosmic::iced::Point::new(1.0, 1.0));
    let limits = layout::Limits::new(Size::ZERO, viewport.size());
    let node = widget.layout(tree, &renderer, &limits);
    let layout = Layout::new(&node);
    let mut texts = Texts::default();
    widget.operate(tree, layout, &renderer, &mut texts);
    let mut messages = Vec::new();
    for event in [
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Window(cosmic::iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        )),
    ] {
        widget.update(
            tree,
            &event,
            layout,
            cursor,
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &viewport,
        );
    }
    let style = renderer::Style {
        icon_color: cosmic::iced::Color::BLACK,
        text_color: cosmic::iced::Color::BLACK,
        scale_factor: 1.0,
    };
    widget.draw(
        tree,
        &mut renderer,
        &theme,
        &style,
        layout,
        cursor,
        &viewport,
    );
    let interaction = widget.mouse_interaction(tree, layout, cursor, &viewport, &renderer);
    let mut destinations = DndDestinationRectangles::new();
    widget.drag_destinations(tree, layout, &renderer, &mut destinations);
    #[cfg(feature = "a11y")]
    let a11y_nodes = widget.a11y_nodes(layout, tree, cursor).root().len();
    #[cfg(not(feature = "a11y"))]
    let a11y_nodes = 0;
    let overlay = widget.overlay(tree, layout, &renderer, &viewport, Vector::ZERO);
    Answers {
        size: node.size(),
        texts: texts.0,
        messages: messages.len(),
        interaction,
        overlay: overlay.is_some(),
        destinations: destinations.into_rectangles().len(),
        a11y_nodes,
    }
}

#[test]
fn a_hook_reaches_the_content_and_does_nothing_where_its_tree_is_missing() {
    let drawn = Rc::new(Cell::new(0));
    let mut wrapper = Wrapper {
        content: Element::new(Loud {
            drawn: drawn.clone(),
        }),
    };
    let mut tree = Tree::new(&wrapper as &dyn Widget<(), Theme, cosmic::Renderer>);
    assert_eq!(
        run(&mut wrapper, &mut tree),
        Answers {
            size: SIZE,
            texts: 1,
            messages: 2,
            interaction: mouse::Interaction::Grab,
            overlay: true,
            destinations: 1,
            a11y_nodes: usize::from(cfg!(feature = "a11y")),
        }
    );
    assert_eq!(drawn.get(), 1);
    tree.children.clear();
    assert_eq!(run(&mut wrapper, &mut tree), Answers::default());
    assert_eq!(drawn.get(), 1, "drawn no more");
}

/// The box of a line, without its menu
fn entry(short: &crate::ShortTextBox) -> crate::text_entry::TextEntry<'_, ()> {
    use crate::text_entry::{Secrecy, TextEntry};
    TextEntry::new(
        short.value(),
        Secrecy::Open,
        (short.place, 0),
        "".into(),
        std::rc::Rc::new(|_| ()),
        true,
        crate::view::measures::ENTRY,
    )
}

/// Two widgets that keep state of their own beside their content's and write
/// most hooks by hand: a text box's frame, and a one-line text box's field
/// The field has its room and its node all the same, which nothing in the tree says
#[test]
fn a_text_boxs_hooks_do_nothing_where_the_boxs_tree_is_missing() {
    let editor = crate::TextBox::<()>::starting_with("words", crate::text_box::Caret::End);
    let mut frame = crate::text_box::shift_click(
        cosmic::iced::widget::text_editor(&editor).on_action(|_| ()),
        (),
    );
    let mut tree = Tree::new(frame.as_widget());
    tree.children.clear();
    assert_eq!(run(frame.as_widget_mut(), &mut tree), Answers::default());

    let short = crate::ShortTextBox::<()>::starting_with("words");
    let mut field = entry(&short);
    let mut tree = Tree::new(&field as &dyn Widget<(), Theme, cosmic::Renderer>);
    let whole = run(&mut field, &mut tree);
    tree.children.clear();
    let missing = Answers {
        size: whole.size,
        a11y_nodes: whole.a11y_nodes,
        ..Answers::default()
    };
    assert_eq!(run(&mut field, &mut tree), missing);
    assert_eq!(field.take_text_menu_request(&mut tree), None);
    // Its menu offers nothing, and would not if there was something to paste
    let context = TextMenuContext {
        clipboard_has_text: true,
        ..field.text_menu_context(&tree)
    };
    for action in [
        TextAction::Cut,
        TextAction::Copy,
        TextAction::Paste,
        TextAction::SelectAll,
    ] {
        assert!(!context.allows(action), "{action:?}");
    }
}

/// A `diff` makes a missing tree anew, and the hooks reach the content again
#[test]
fn a_diff_makes_the_contents_missing_tree_anew() {
    let mended = |widget: &mut dyn Widget<(), Theme, cosmic::Renderer>| {
        let mut tree = Tree::new(&*widget);
        let whole = run(widget, &mut tree);
        assert_ne!(whole.size, Size::ZERO, "there is something to lay out");
        tree.children.clear();
        tree.diff(&mut *widget);
        assert_eq!(run(widget, &mut tree), whole);
    };
    mended(&mut Wrapper {
        content: Element::new(Loud::default()),
    });
    let short = crate::ShortTextBox::<()>::starting_with("words");
    mended(&mut entry(&short));
    mended(&mut crate::text_menu(
        entry(&short),
        &crate::text_menu::tests::words(),
        |name| cosmic::widget::icon::from_name(name).handle(),
    ));
}
