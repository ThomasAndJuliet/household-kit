// SPDX-License-Identifier: GPL-3.0-only

//! The command box ([`CommandBox`]): monospace text in an inset rounded well
//! that wraps cleanly, ranges from three lines up to a bounded height and
//! scrolls inside itself by pointer and keyboard.
//!
//! No Copy button is drawn on the box. Calling [`CommandBox::copy`] attaches a
//! context menu with a single Copy action that writes the whole command text
//! to the clipboard and sends the caller's message.

use super::part::decorated;
use super::{Extent, IntoPart, Kind, Leaf, Level, Menu, MenuItem, Part, TextStyle, Value, Width};
use super::{leaf, scroller};
use crate::forward::InChild;
use crate::scroll::scroll_by_key;
use crate::surface;
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::widget::icon;
use cosmic::{Element, Renderer, Theme};
use std::borrow::Cow;

/// The least height of a command box's text area (section 7.1 of the design).
pub(super) const COMMAND_FLOOR_LINES: u16 = 3;

/// The greatest height of a command box's text area before it scrolls inside
/// itself: 11 lines (220 px at interface size 14, scaling with the type scale),
/// matching the application's bounded approval detail cap so a card in a
/// scrolling column cannot push its answers out of sight (L7).
pub(super) const COMMAND_CAP_LINES: u16 = 11;

/// A monospace command shown whole in an inset rounded well, scrolling inside
/// itself from three lines up to eleven lines by pointer and keyboard.
///
/// Wrapping follows [`TextStyle::Monospace`] (`WordOrGlyph`: wraps at spaces
/// and breaks long unbroken tokens inside words so nothing clips).
///
/// ```
/// use household_widgets::view::{CommandBox, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Copied,
/// }
///
/// fn command<'a>(text: &'a str) -> Part<'a, Message> {
///     CommandBox::new(text).copy(Message::Copied).into()
/// }
/// ```
#[derive(Clone, Debug)]
pub struct CommandBox<'a, Message> {
    text: Cow<'a, str>,
    copy: Option<Message>,
}

impl<'a, Message> CommandBox<'a, Message> {
    /// A command box showing `text` in monospace.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            copy: None,
        }
    }

    /// Adds Copy to the box's context menu. Choosing it writes the whole text
    /// to the clipboard and sends `message`.
    pub fn copy(mut self, message: Message) -> Self {
        self.copy = Some(message);
        self
    }
}

impl<'a, Message: Clone + 'static> IntoPart<'a, Message> for CommandBox<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let Self { text, copy } = self;
        let full_text = copy.as_ref().map(|_| text.to_string());
        let code: Part<'a, Message> = leaf(CommandText { text })
            .shrinks_to(Extent::characters(8))
            .grows();
        let body = scroller(code)
            .ranges_from(Extent::lines(COMMAND_FLOOR_LINES))
            .up_to(Extent::lines(COMMAND_CAP_LINES))
            .into_part()
            .grows();
        let boxed = decorated(Kind::Sample, body, |content| {
            Element::new(CommandSurface { content })
        })
        .grows()
        .marking_own_scroller();
        match (copy, full_text) {
            (Some(message), Some(full)) => {
                let item =
                    MenuItem::new("Copy", message).icon(icon::from_name("edit-copy-symbolic"));
                let menu = Menu::new().copy_item(item, full);
                boxed.named_if_not("command").menu(menu)
            }
            _ => boxed,
        }
    }
}

impl<'a, Message: Clone + 'static> From<CommandBox<'a, Message>> for Part<'a, Message> {
    fn from(box_: CommandBox<'a, Message>) -> Self {
        box_.into_part()
    }
}

/// The monospace text inside a [`CommandBox`]: one value leaf to the engine.
#[derive(Clone, Debug, Value)]
struct CommandText<'a> {
    text: Cow<'a, str>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for CommandText<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        TextStyle::Monospace.text(self.text.clone()).into()
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// Paints the command box's inset neutral surface and handles vertical
/// keyboard scrolling over its inner scroller.
struct CommandSurface<'a, Message> {
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, Theme, Renderer> for CommandSurface<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        diff,
        size,
        layout,
        operate,
        mouse_interaction,
        overlay,
        drag_destinations,
        a11y_nodes
    );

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
        scroll_by_key(
            self.content.as_widget_mut(),
            &mut tree.children,
            layout,
            renderer,
            event,
            shell,
        );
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
        let paint = surface::contoured(household_tones::Surface::Page, None, theme);
        surface::draw(renderer, &paint, layout.bounds(), None, &[]);
        let inner = paint.handed_on(style);
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            &inner,
            layout,
            cursor,
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::{boxes_in, named};
    use super::super::{check, stages};
    use super::*;
    use crate::focus::{LeavesTheFocus, leaves_the_focus};
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::Point;
    use cosmic::iced::advanced::widget::{Id, operation};
    use cosmic::iced::keyboard::key::Named;
    use std::time::Instant;

    #[derive(Debug, Default)]
    struct ScrollY(Option<f32>);
    leaves_the_focus!(ScrollY);
    impl LeavesTheFocus for ScrollY {
        fn scrollable(
            &mut self,
            _: Option<&Id>,
            _: Rectangle,
            _: Rectangle,
            moved: Vector,
            _: &mut dyn operation::Scrollable,
        ) {
            if self.0.is_none() {
                self.0 = Some(moved.y);
            }
        }
    }

    #[test]
    fn command_text_may_be_kept_by_value() {
        let leaf = CommandText {
            text: Cow::Borrowed("cargo test --locked -p household-widgets"),
        };
        assert_eq!(check::<(), _>(&leaf, &renderer()), []);
    }

    #[test]
    fn command_box_ranges_from_three_lines_to_cap_and_has_no_problems() {
        let short = "echo ok";
        let long = (1..=60)
            .map(|i| format!("cargo test --locked case_{i:02}"))
            .collect::<Vec<_>>()
            .join("\n");
        let inset = Kind::Sample.inset();
        let inset_y = inset.top + inset.bottom;
        let line = TextStyle::Interface.line();

        let short_part = CommandBox::<()>::new(short).named("cmd");
        let long_part = CommandBox::<()>::new(long).named("cmd");

        let short_view = stages(Vec::<Part<'_, ()>>::new(), short_part.clone());
        let long_view = stages(Vec::<Part<'_, ()>>::new(), long_part.clone());
        assert_eq!(
            short_view.problems(&renderer(), Size::new(340.0, 500.0)),
            []
        );
        assert_eq!(long_view.problems(&renderer(), Size::new(340.0, 500.0)), []);

        let short_box = named(&boxes_in(&short_part, 340.0, 500.0), "cmd");
        let long_box = named(&boxes_in(&long_part, 340.0, 500.0), "cmd");
        assert_eq!(
            short_box.height,
            f32::from(COMMAND_FLOOR_LINES) * line + inset_y
        );
        assert_eq!(
            long_box.height,
            f32::from(COMMAND_CAP_LINES) * line + inset_y
        );
    }

    #[test]
    fn command_box_scrolls_by_keyboard_and_context_menu_copies_whole_text() {
        #[derive(Clone, Debug, PartialEq)]
        enum Msg {
            Copied,
        }

        let long: String = (1..=40)
            .map(|i| format!("cargo test --locked line_{i:02}"))
            .collect::<Vec<_>>()
            .join("\n");
        let expected = long.clone();

        let view = move || -> Element<'static, Msg> {
            let cmd = CommandBox::new(long.clone()).copy(Msg::Copied).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), cmd).into()
        };

        let mut window = Mounted::new(Size::new(320.0, 260.0));
        window.frame(&view, Instant::now());

        let mut before = ScrollY::default();
        window.operate(&view, &mut before);
        assert_eq!(before.0, Some(0.0));

        // Keyboard scrolling advances the command box
        let _ = window.key(&view, Named::PageDown);
        let mut after = ScrollY::default();
        window.operate(&view, &mut after);
        assert!(
            after.0.unwrap_or(0.0) > 0.0,
            "PageDown should scroll the command box: {after:?}"
        );

        // Right-clicking opens the Copy menu; activating Copy writes the whole
        // command to the clipboard and sends the message
        let _ = window.press(&view, Point::new(40.0, 40.0), mouse::Button::Right);
        assert!(window.open_menu().is_some(), "context menu should open");
        let copy_row = window.menu_row("Copy").expect("Copy row in context menu");
        let sent = window.press(&view, copy_row.center(), mouse::Button::Left);
        assert_eq!(sent, [Msg::Copied]);
        assert_eq!(window.copied.0.as_deref(), Some(expected.as_str()));
    }

    #[test]
    fn command_box_without_copy_has_no_context_menu() {
        let view = || -> Element<'static, ()> {
            let cmd = CommandBox::<()>::new("echo hello").into_part();
            stages(Vec::<Part<'static, ()>>::new(), cmd).into()
        };
        let mut window = Mounted::new(Size::new(320.0, 200.0));
        window.frame(&view, Instant::now());
        let _ = window.press(&view, Point::new(40.0, 40.0), mouse::Button::Right);
        assert!(window.open_menu().is_none());
    }
}
