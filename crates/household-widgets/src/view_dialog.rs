// SPDX-License-Identifier: GPL-3.0-only

//! The dialog: a question, or something to read, that stands over a window's view until
//! the person has answered it ([`Dialog`]).
//!
//! Which layer it is, what is covered under it, who has the focus and whose a held key is
//! are the window's to see to (`crate::window_layers`). Here is what the dialog says and
//! how it is laid out:
//!
//! 1. its words and its actions as they are, where the window has room for them;
//! 2. the title and the actions stay, and the body scrolls, from three lines;
//! 3. the title scrolls with the body, from one line;
//! 4. the same with less room round it, which has to do for the least window.
//!
//! The actions are in sight in each of them, on as many lines as they need. The words
//! scroll by the arrows, Page Up, Page Down, Home and End too.

use super::{ActionButton, Extent, IntoPart, Kind, Part, Text, TextStyle, measures, scroller};
use super::{Stage, column, stages, wrap};
use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::forward::InChild;
use crate::popup::is_escape;
use crate::popup_surface::shadow_padding;
use crate::spacing::SPACE_S;
use crate::window_layers::Layer;
use cosmic::iced::advanced::renderer::{Quad, Renderer as _};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::scrollable::AbsoluteOffset;
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard};
use cosmic::{Element, Renderer, Theme};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

/// A dialog over a window's view: a question ([`asks`](Self::asks)) or something to
/// read ([`tells`](Self::tells)). A window shows it where its root is told of one
/// ([`Mount::dialog`](crate::window::Mount::dialog)).
///
/// It is for what the person has to answer before anything else: what cannot be undone,
/// or takes hours. What can be undone is done, and can be undone after.
///
/// **It opens by the person's own act**, and so it takes the keyboard. The focus is at
/// the action, or at Cancel where the action cannot be undone or cannot be pressed yet.
/// Tab goes round in it, and Escape leaves it. It gives the focus back when it closes.
///
/// **It closes when the application shows none**, and never by itself: each of its
/// messages is one that the application answers by a view without it, or with it still
/// there while the action is [`under_way`](ActionButton::under_way).
///
/// **Its name says which question it is and about which thing.** A question about
/// another thing that takes its place starts afresh: a press that began on the one does
/// not answer the other.
///
/// ```
/// use household_widgets::view::{ActionButton, Dialog};
///
/// #[derive(Clone)]
/// enum Message {
///     Fell(u32),
///     Leave,
/// }
///
/// struct Tree {
///     id: u32,
///     name: String,
/// }
///
/// fn question(tree: &Tree) -> Dialog<'_, Message> {
///     Dialog::asks(
///         ("fell", tree.id),
///         format!("Fell the {}?", tree.name),
///         ActionButton::destructive("Fell", Message::Fell(tree.id)),
///         Message::Leave,
///     )
///     .body("It took sixty years to grow.")
/// }
/// ```
///
/// There is a way out of each, and no other way to write one:
///
/// ```compile_fail,E0061
/// use household_widgets::view::{ActionButton, Dialog};
///
/// let question = Dialog::asks(("fell", 3), "Fell the elm?", ActionButton::destructive("Fell", ()));
/// ```
///
/// ```compile_fail,E0061
/// use household_widgets::view::Dialog;
///
/// let news = Dialog::<()>::tells(("felled", 3), "The elm was felled");
/// ```
pub struct Dialog<'a, Message> {
    /// Which it is, and about which thing
    name: String,
    title: Cow<'a, str>,
    body: Option<Cow<'a, str>>,
    action: Option<ActionButton<Message>>,
    other: Option<ActionButton<Message>>,
    /// The way out: what the button for it reads, and what that and Escape send
    leaves: (&'static str, Message),
}

impl<'a, Message: Clone + 'a> Dialog<'a, Message> {
    fn new(
        (kind, about): (&'static str, impl Hash),
        title: impl Into<Cow<'a, str>>,
        action: Option<ActionButton<Message>>,
        leaves: (&'static str, Message),
    ) -> Self {
        let mut which = DefaultHasher::new();
        about.hash(&mut which);
        Self {
            name: format!("dialog/{kind}/{:x}", which.finish()),
            title: title.into(),
            body: None,
            action,
            other: None,
            leaves,
        }
    }

    /// The question `title`, which `action` answers. `leave` is sent by Cancel and by
    /// Escape.
    ///
    /// `name` is the kind of question and the thing it is about, by what tells that from
    /// others of its kind; `()` where there is one alone. The action says what it does
    /// ("Delete", not "Yes"), and is ready, not ready, or under way as any button is. It
    /// is drawn as the main action, or the destructive one, whatever weight it was given.
    pub fn asks(
        name: (&'static str, impl Hash),
        title: impl Into<Cow<'a, str>>,
        action: ActionButton<Message>,
        leave: Message,
    ) -> Self {
        Self::new(name, title, Some(action.main()), ("Cancel", leave))
    }

    /// Something to read, called `title`, with Close alone. `leave` is sent by that and
    /// by Escape. `name` is as a question's ([`asks`](Self::asks)).
    pub fn tells(
        name: (&'static str, impl Hash),
        title: impl Into<Cow<'a, str>>,
        leave: Message,
    ) -> Self {
        Self::new(name, title, None, ("Close", leave))
    }

    /// With `body` under the title: what follows from the action, or what there is to
    /// read. An empty body is none.
    pub fn body(mut self, body: impl Into<Cow<'a, str>>) -> Self {
        let body = body.into();
        self.body = (!body.is_empty()).then_some(body);
        self
    }

    /// With one other choice, between the action and the way out.
    pub fn or(mut self, label: impl Into<String>, message: Message) -> Self {
        self.other = Some(ActionButton::secondary(label, message));
        self
    }

    /// The layer of a window that this is
    pub(crate) fn layer(self) -> Layer<'a, Message> {
        let Self {
            name,
            title,
            body,
            action,
            other,
            leaves: (leaves, leave),
        } = self;
        let is_alert = action.as_ref().is_some_and(ActionButton::is_destructive);
        let begins_at_the_action =
            !is_alert && action.as_ref().is_some_and(ActionButton::can_be_pressed);
        // The window gives the focus back to a control by its name, so each has one
        let [at_the_action, at_the_other, at_the_way_out] =
            ["action", "other", "leave"].map(|which| Id::from(format!("{name}/{which}")));

        let way_out = ActionButton::secondary(leaves, leave.clone());
        let buttons = [
            action.map(|action| ("action", action.known_as(at_the_action.clone()))),
            other.map(|other| ("other", other.known_as(at_the_other))),
            Some(("leave", way_out.known_as(at_the_way_out.clone()))),
        ];
        // Each keeps the focus by its id from one arrangement to the next. One with more
        // words than there is room for is cut
        let buttons = buttons.into_iter().flatten();
        let buttons = buttons.map(|(name, it)| it.shrinks_to(measures::LABEL).named(name));
        let actions = wrap(Kind::GroupRelated, buttons).named("actions");

        let content = view(title.clone(), body.clone(), actions);
        // No wider than a dialog, and as high as what it shows
        let content = cosmic::widget::container(Element::from(content.instance(&name)))
            .max_width(measures::SAID_OVER.pixels())
            .height(Length::Shrink);
        let shadow = shadow_padding();
        let content = cosmic::widget::container(content)
            .padding(shadow.left(SPACE_S).right(SPACE_S))
            .center(Length::Fill);
        let name = Id::from(name);
        let modal = Modal {
            content: content.into(),
            said: Said {
                name: name.clone(),
                title: title.into_owned(),
                body: body.map(Cow::into_owned),
                is_alert,
            },
            leave,
        };
        let begins_at = match begins_at_the_action {
            true => at_the_action,
            false => at_the_way_out,
        };
        Layer::dialog(name, Element::new(modal), begins_at)
    }
}

/// The arrangements of the module's documentation
fn view<'a, Message: 'a>(
    title: Cow<'a, str>,
    body: Option<Cow<'a, str>>,
    actions: Part<'a, Message>,
) -> super::View<'a, Message> {
    let title: Part<'a, Message> = Text::new(TextStyle::SectionHeading, title).named("title");
    let body: Option<Part<'a, Message>> =
        body.map(|body| Text::new(TextStyle::Interface, body).named("body"));
    let dialog = |kind: Kind, words: Vec<Part<'a, Message>>| {
        let parts = words.into_iter().chain([actions.clone()]);
        column(kind, parts).grows().named("dialog")
    };
    let words = || [title.clone()].into_iter().chain(body.clone());
    // As high as what it holds, where that is less than there is room for
    let whole = || {
        let words = scroller(column(Kind::GroupRelated, words()));
        let words = words.ranges_from(Extent::lines(1));
        vec![words.up_to(Extent::lines(u16::MAX)).named("words")]
    };
    let scrolled = body.clone().map(|body| {
        let body = scroller(body).ranges_from(Extent::lines(3)).named("words");
        dialog(Kind::Dialog, vec![title.clone(), body])
    });
    let earlier = [Some(dialog(Kind::Dialog, words().collect())), scrolled];
    let earlier = earlier
        .into_iter()
        .flatten()
        .chain([dialog(Kind::Dialog, whole())]);
    let earlier: Vec<Stage<'a, Message>> = earlier.map(Stage::from).collect();
    stages(earlier, dialog(Kind::LowDialog, whole()))
}

/// The dialog on its shade, which fills the window: what it is to assistive technology,
/// and what the keys do that are the whole dialog's: Escape, and those that scroll
struct Modal<'a, Message> {
    content: Element<'a, Message>,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    said: Said,
    leave: Message,
}

/// What assistive technology is told of a dialog
#[cfg_attr(
    not(feature = "a11y"),
    expect(dead_code, reason = "assistive technology alone is told it")
)]
struct Said {
    name: Id,
    title: String,
    body: Option<String>,
    /// Its action cannot be undone
    is_alert: bool,
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Modal<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, layout, operate, mouse_interaction, overlay, drag_destinations);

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
        if is_escape(event) && !shell.is_event_captured() {
            shell.capture_event();
            // Held it is this press still, though the dialog is there yet
            if !matches!(
                event,
                Event::Keyboard(keyboard::Event::KeyPressed { repeat: true, .. })
            ) {
                shell.publish(self.leave.clone());
            }
        }
        if !shell.is_event_captured()
            && let Some(turn) = Turn::by(event)
        {
            let content = self.content.as_widget_mut();
            let mut words = Words::default();
            content.operate_in(&mut tree.children, layout, renderer, &mut words);
            words.to = words.turned(turn);
            if words.to.is_some() {
                words.met = 0;
                content.operate_in(&mut tree.children, layout, renderer, &mut words);
                shell.capture_event();
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            }
        }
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
        let shade = Quad {
            bounds: layout.bounds(),
            snap: true,
            ..Quad::default()
        };
        renderer.fill_quad(shade, crate::surface::shade(theme));
        let content = self.content.as_widget();
        content.draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let mut node = Node::new(match self.said.is_alert {
            true => Role::AlertDialog,
            false => Role::Dialog,
        });
        // The dialog's own box, in the shade that fills the window
        let bounds = layout.children().next().unwrap_or(layout).bounds();
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_modal();
        node.set_label(self.said.title.clone());
        if let Some(body) = &self.said.body {
            node.set_description(body.clone());
        }
        let content = self.content.as_widget();
        // The words are there to be read again, line by line. The dialog has said them
        // as it opened, and so they do not speak up by themselves
        let mut told = content.a11y_nodes_in(layout, &tree.children, cursor);
        told.root_mut().iter_mut().for_each(is_silent);
        told.children_mut().iter_mut().for_each(is_silent);
        A11yTree::node_with_child_tree(A11yNode::new(node, self.said.name.clone()), told)
    }
}

/// A text says nothing by itself, where the toolkit has each announced
#[cfg(feature = "a11y")]
pub(super) fn is_silent(node: &mut iced_accessibility::A11yNode) {
    let node = node.node_mut();
    if node.role() == iced_accessibility::accesskit::Role::Paragraph {
        node.clear_live();
    }
}

// --- The words by the keyboard -------------------------------------------------

/// How far a key moves the words, which have nothing in them that Tab could go to
#[derive(Clone, Copy)]
enum Turn {
    /// By so many lines, up where that is less than nothing
    Lines(f32),
    /// By what is seen, less a line to go on from
    Pages(f32),
    ToTheBeginning,
    ToTheEnd,
}

impl Turn {
    fn by(event: &Event) -> Option<Self> {
        use keyboard::{Event::KeyPressed, Key, key::Named};
        let Event::Keyboard(KeyPressed {
            key: Key::Named(key),
            modifiers,
            ..
        }) = event
        else {
            return None;
        };
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return None;
        }
        Some(match key {
            Named::ArrowUp => Self::Lines(-2.0),
            Named::ArrowDown => Self::Lines(2.0),
            Named::PageUp => Self::Pages(-1.0),
            Named::PageDown => Self::Pages(1.0),
            Named::Home => Self::ToTheBeginning,
            Named::End => Self::ToTheEnd,
            _ => return None,
        })
    }
}

/// Finds what scrolls in a dialog, and moves one of them. That is its words, and where
/// not even the least arrangement fits, all of it round them
#[derive(Default)]
struct Words {
    /// How much of each is seen, how far it can be moved, and how far it is. What is in
    /// another comes before that
    found: Vec<(f32, f32, f32)>,
    /// The number of the one to move, and to where
    to: Option<(usize, f32)>,
    met: usize,
}

impl Words {
    /// Which one `turn` moves, and to where: the innermost that can go that way
    fn turned(&self, turn: Turn) -> Option<(usize, f32)> {
        let line = Extent::lines(1).pixels();
        let found = self.found.iter().enumerate();
        let mut turned = found.map(|(at, &(seen, most, now))| {
            let to = match turn {
                Turn::Lines(lines) => now + lines * line,
                Turn::Pages(pages) => now + pages * (seen - line).max(line),
                Turn::ToTheBeginning => 0.0,
                Turn::ToTheEnd => most,
            };
            (at, now, to.clamp(0.0, most))
        });
        let moved = turned.find(|(_, now, to)| (to - now).abs() > f32::EPSILON);
        moved.map(|(at, _, to)| (at, to))
    }
}

leaves_the_focus!(Words);
impl LeavesTheFocus for Words {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        moved: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        match self.to {
            Some((at, y)) if at == self.met => {
                state.scroll_to(AbsoluteOffset {
                    x: None,
                    y: Some(y),
                });
            }
            Some(_) => {}
            None => {
                let most = (content.height - bounds.height).max(0.0);
                self.found.push((bounds.height, most, moved.y));
            }
        }
        self.met += 1;
    }
}

#[cfg(test)]
#[path = "view_dialog_tests.rs"]
mod tests;
