// SPDX-License-Identifier: GPL-3.0-only

//! Section tabs: the fixed parts of an application, of which one shows. The
//! tabs that a user opens and closes are [`tab_strip`](crate::tab_strip)'s.
//! They are one queryable child of a recursive layout.
//!
//! **A tab** is a button of the kit's (`pressable.rs`) which acts as the
//! mouse goes down on it. Its label is in the `InterfaceEmphasised` style,
//! current or not (the library's fixed-section navigation: every label
//! semibold), and its icon is letter-sized beside it; a caller gives neither a
//! size nor a font. It is 44 high, or as high as its caller says, at every
//! interface size, which does not follow `text_style.rs` and is in its list.
//!
//! **The bar** ([`Bar`]) holds the tabs side by side, each as wide as what is
//! in it. In the full form each tab is its label. In the compact form each is
//! its icon, the current one with its label too, and the others say their names
//! in a tip at the pointer.
//!
//! **The keyboard.** The bar is one stop: Tab comes to the current tab and goes
//! on past the others. Left, Right, Home and End move the focus among the tabs,
//! and Enter or Space goes to the one that has it. A bar that scrolls brings the
//! tab that gets the focus into view, and the current tab when that changes. A menu
//! only borrows the focus, and the bar stays where it is as one opens and closes.
//!
//! The narrowest form is libcosmic's own dropdown still, given the `Interface`
//! style's size, line and font.

use crate::forward::InChild;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Padding, Point, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};

use crate::focus::{FocusProbe, Loan, RevealTarget, Wanted};
use crate::layout::{Child, Level, child};
use crate::list_navigation::Axis;
use crate::pressable::{Ink, Paint, Pressable, Said, Standing, State};
use crate::scroll::{SCROLLBAR_GAP, SCROLLBAR_WIDTH};
use crate::spacing::{Kind, SPACE_S};
use crate::tab_strip::{Lined, content_colour};
use crate::text_style::TextStyle;

/// A tab's label, current or not
const LABEL: TextStyle = TextStyle::InterfaceEmphasised;

#[derive(Clone)]
pub struct Tab {
    pub label: String,
    pub icon: widget::icon::Handle,
}

/// The sections and which of them is current, kept by the application: call
/// [`Model::select`] whenever its own selected section changes.
pub struct Model {
    items: Vec<Tab>,
    names: Vec<String>,
    /// Each tab's identity for the focus, the same from view to view
    ids: Vec<Id>,
    selected: usize,
    button_height: u16,
}

impl Model {
    pub fn new(items: Vec<Tab>, selected: usize) -> Self {
        assert!(!items.is_empty(), "a tab strip has at least one section");
        let mut model = Self {
            names: items.iter().map(|item| item.label.clone()).collect(),
            ids: items.iter().map(|_| Id::unique()).collect(),
            items,
            selected: 0,
            button_height: 44,
        };
        model.select(selected);
        model
    }

    pub fn select(&mut self, selected: usize) {
        assert!(selected < self.items.len());
        self.selected = selected;
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn button_height(mut self, height: u16) -> Self {
        self.button_height = height;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overflow {
    /// Labels at 0/1, active label and icons at 2, named dropdown at 3.
    Dropdown,
    /// Full labels at 0; a horizontally scrolling viewport at 1/2/3.
    /// Reserves 10px below the button height for the scrollbar and gap.
    Scroll { minimum_viewport: f32 },
}

/// What a tab draws, as COSMIC's tab bar does: the current tab has a fill of a
/// fifth of the neutral, and hover and press lay a wash over what is there. The
/// words keep their colour in every state
fn paint(current: bool, state: State, theme: &Theme) -> Paint {
    let cosmic = theme.cosmic();
    let neutral = |a| cosmic::iced::Color {
        a,
        ..cosmic.palette.neutral_5.into()
    };
    let ink = Ink::Colour(content_colour(theme, current, None));
    let [left, right, ..] = cosmic.corner_radii.radius_s;
    Paint {
        background: current.then(|| neutral(0.2)),
        overlay: match state {
            State::Rest | State::Disabled => None,
            State::Hovered => Some(neutral(0.3)),
            State::Pressed => Some(neutral(0.25)),
        },
        text: ink,
        icon: ink,
        border: None,
        corners: [left, right, 0.0, 0.0],
    }
}

/// Tab `index`, which is `item`, in the full bar or the compact one
fn tab<'a, Message: Clone + 'static>(
    item: &Tab,
    id: &Id,
    index: usize,
    current: bool,
    compact: bool,
    height: u16,
    on_select: fn(usize) -> Message,
) -> Element<'a, Message> {
    let icon: Option<Element<'a, Message>> = compact.then(|| {
        let icon = widget::icon::icon(item.icon.clone());
        icon.size(LABEL.letter_sized()).into()
    });
    let label = (!compact || current).then(|| {
        let words = LABEL.text(item.label.clone());
        words
            .wrapping(cosmic::iced::widget::text::Wrapping::None)
            .into()
    });
    let content: Vec<Element<'a, Message>> = icon.into_iter().chain(label).collect();
    let content = widget::row::with_children(content)
        .spacing(Kind::Tab.gap())
        .align_y(cosmic::iced::Alignment::Center);
    // The tip stands in the button and not round it: the toolkit's tooltip does
    // not hand on what its content tells assistive technology. The room about
    // the words is inside the tip's place, which is so the whole tab
    let height = Length::Fixed(f32::from(height));
    let content = widget::container(content)
        .padding(Padding::ZERO.left(SPACE_S).right(SPACE_S))
        .center_y(height);
    let content = crate::native_tooltip(
        content,
        crate::tooltip::tip_words(item.label.clone()),
        widget::tooltip::Position::FollowCursor,
        !compact || current,
    );
    let button = Pressable::new(content, move |state, theme| paint(current, state, theme))
        .id(id.clone())
        .height(height)
        .at_once()
        .on_press_maybe(Some(on_select(index)))
        .said(Said {
            name: Some(item.label.clone()),
            standing: Standing::Current(current),
            reason: None,
        });
    Element::new(Lined::new(button.into(), current, None))
}

fn bar<'a, Message: Clone + 'static>(
    model: &'a Model,
    compact: bool,
    on_select: fn(usize) -> Message,
) -> Element<'a, Message> {
    let tabs = model.items.iter().zip(&model.ids).enumerate();
    let tabs = tabs.map(|(index, (item, id))| {
        let current = index == model.selected;
        let height = model.button_height;
        tab(item, id, index, current, compact, height, on_select)
    });
    Element::new(Bar {
        tabs: tabs.collect(),
        ids: &model.ids,
        current: model.selected,
        height: f32::from(model.button_height),
    })
}

/// A tab strip reports its own measurements; the enclosing parent chooses the
/// level and allocated box. It never restarts level selection internally.
pub fn strip<'a, Message: Clone + 'static>(
    model: &'a Model,
    overflow: Overflow,
    on_select: fn(usize) -> Message,
) -> Child<'a, Message> {
    if let Overflow::Scroll { minimum_viewport } = overflow {
        assert!(minimum_viewport.is_finite() && minimum_viewport >= 0.0);
    }
    child(move |level| match (overflow, level) {
        (Overflow::Dropdown, Level::AllPermitted) => widget::container(
            widget::dropdown(&model.names, Some(model.selected), on_select)
                .text_size(TextStyle::Interface.size())
                .text_line_height(TextStyle::Interface.line_height())
                .font(TextStyle::Interface.font()),
        )
        .height(Length::Fixed(f32::from(model.button_height)))
        .into(),
        (Overflow::Scroll { .. }, _) => {
            let content = cosmic::iced::widget::scrollable(bar(model, false, on_select))
                .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
                    cosmic::iced::widget::scrollable::Scrollbar::new()
                        .width(SCROLLBAR_WIDTH)
                        .scroller_width(SCROLLBAR_WIDTH)
                        .spacing(SCROLLBAR_GAP),
                ))
                .width(Length::Fill)
                .height(Length::Fixed(
                    f32::from(model.button_height) + SCROLLBAR_WIDTH + SCROLLBAR_GAP,
                ))
                .into();
            Element::new(Reveal { model, content })
        }
        (Overflow::Dropdown, _) => bar(model, level == Level::Strong, on_select),
    })
    .minimum_width(move |level, preferred| match overflow {
        Overflow::Scroll { minimum_viewport } if level >= Level::Mild => {
            minimum_viewport.min(preferred.width)
        }
        _ => preferred.width,
    })
}

/// The tabs side by side, each as wide as it needs, and one stop for the
/// keyboard
struct Bar<'a, Message> {
    tabs: Vec<Element<'a, Message>>,
    ids: &'a [Id],
    current: usize,
    height: f32,
}

impl<'a, Message> Bar<'a, Message> {
    /// Each tab with its tree and its place
    fn held<'b, 'l>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'l>,
    ) -> impl Iterator<Item = ((&'b mut Element<'a, Message>, &'b mut Tree), Layout<'l>)>
    where
        Self: 'b,
    {
        let offset = layout.virtual_offset();
        let places = layout.children();
        (self.tabs.iter_mut())
            .zip(&mut tree.children)
            .zip(places.map(move |place| place.with_virtual_offset(offset)))
    }

    /// The tab that has the focus
    fn focused(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Option<usize> {
        let mut probe = FocusProbe::default();
        for ((tab, tree), layout) in self.held(tree, layout) {
            let tab = tab.as_widget_mut();
            tab.operate(tree, layout, renderer, &mut probe);
        }
        let focused = probe.focused?;
        self.ids.iter().position(|id| *id == focused)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Bar<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.tabs.iter().map(Tree::new).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.tabs);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(self.height))
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, _: &layout::Limits) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, self.height));
        let mut width = 0.0;
        let mut places = Vec::with_capacity(self.tabs.len());
        for (tab, tree) in self.tabs.iter_mut().zip(&mut tree.children) {
            let place = tab.as_widget_mut().layout(tree, renderer, &limits);
            let start = width;
            width += place.size().width;
            places.push(place.move_to(Point::new(start, 0.0)));
        }
        layout::Node::with_children(Size::new(width, self.height), places)
    }
    /// One stop: the tab that has the focus, and while none has it the current
    /// one. An operation that gives the focus to a tab by its name is handed them
    /// all ([`Wanted`])
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        let focused = self.focused(tree, layout, renderer);
        let stop = focused.unwrap_or(self.current);
        let mut wanted = Wanted::default();
        operation.custom(None, layout.bounds(), &mut wanted);
        let wanted = wanted.0.is_some_and(|id| self.ids.contains(&id));
        operation.traverse(&mut |operation| {
            for (n, ((tab, tree), layout)) in self.held(tree, layout).enumerate() {
                if wanted || n == stop {
                    let tab = tab.as_widget_mut();
                    tab.operate(tree, layout, renderer, operation);
                }
            }
        });
    }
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
        for ((tab, tree), layout) in self.held(tree, layout) {
            tab.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        let Some(direction) = Axis::Horizontal.direction(event) else {
            return;
        };
        if shell.is_event_captured() {
            return;
        }
        let Some(focused) = self.focused(tree, layout, renderer) else {
            return;
        };
        shell.capture_event();
        if let Some(id) = self.ids.get(direction.step(focused, self.ids.len())) {
            let mut focus = operation::focusable::focus::<()>(id.clone());
            for ((tab, tree), layout) in self.held(tree, layout) {
                let tab = tab.as_widget_mut();
                tab.operate(tree, layout, renderer, &mut focus);
            }
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let offset = layout.virtual_offset();
        let tabs = self.tabs.iter().zip(&tree.children).zip(layout.children());
        tabs.map(|((tab, tree), place)| {
            let place = place.with_virtual_offset(offset);
            let tab = tab.as_widget();
            tab.mouse_interaction(tree, place, cursor, viewport, renderer)
        })
        .max()
        .unwrap_or_default()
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
        let offset = layout.virtual_offset();
        let tabs = self.tabs.iter().zip(&tree.children).zip(layout.children());
        for ((tab, tree), place) in tabs {
            let place = place.with_virtual_offset(offset);
            let tab = tab.as_widget();
            tab.draw(tree, renderer, theme, style, place, cursor, viewport);
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.tabs,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let offset = layout.virtual_offset();
        let tabs = self.tabs.iter().zip(&tree.children).zip(layout.children());
        iced_accessibility::A11yTree::join(tabs.map(|((tab, tree), place)| {
            let place = place.with_virtual_offset(offset);
            tab.as_widget().a11y_nodes(place, tree, cursor)
        }))
    }
}

/// What a [`Reveal`] last brought into view
#[derive(Default)]
struct RevealState {
    /// The current tab: which it was, where it was along the bar, and the room it
    /// had
    last: Option<(usize, Rectangle, f32)>,
    /// The tab that had the focus at the last event, or was given it back by a menu
    /// since
    focused: Option<Id>,
}

/// The scrolling bar, which brings the current tab into view when another tab
/// is current, and when the tab or the room has changed its size. The current tab
/// is known by its place, since the bar shows an operation the one tab that is its
/// stop, and that is another while another has the focus. It brings the tab that
/// has the focus into view when another has it, by the arrows or by Tab. A person
/// may scroll either out of view again
struct Reveal<'a, Message> {
    model: &'a Model,
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, Theme, Renderer> for Reveal<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RevealState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(RevealState::default())
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let content = self.content.as_widget_mut();
        let node = content.layout_in(&mut tree.children, renderer, limits);
        let selected = self.model.selected;
        let bar = node.children().first();
        let place = bar.and_then(|bar| bar.children().get(selected));
        let shown = place.map(|tab| (selected, tab.bounds(), node.size().width));
        let state = tree.state.downcast_mut::<RevealState>();
        if state.last != shown {
            state.last = shown;
            if let Some((bar, tab)) = bar.zip(place) {
                let within = bar.bounds().position() - Point::ORIGIN;
                let mut reveal = RevealTarget::at(tab.bounds() + within);
                let place = Layout::new(&node);
                content.operate_in(&mut tree.children, place, renderer, &mut reveal);
            }
        }
        node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut loan = Loan::default();
        operation.custom(None, layout.bounds(), &mut loan);
        let content = self.content.as_widget_mut();
        content.operate_in(&mut tree.children, layout, renderer, operation);
        // Nobody moved the focus to where a menu gives it back: it is noted, and
        // nothing is brought into view for it
        if loan == Loan::GivenBack {
            let mut probe = FocusProbe::default();
            content.operate_in(&mut tree.children, layout, renderer, &mut probe);
            tree.state.downcast_mut::<RevealState>().focused = probe.focused;
        }
    }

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
        let content = self.content.as_widget_mut();
        content.update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let mut probe = FocusProbe::default();
        content.operate_in(&mut tree.children, layout, renderer, &mut probe);
        let state = tree.state.downcast_mut::<RevealState>();
        if state.focused == probe.focused {
            return;
        }
        state.focused.clone_from(&probe.focused);
        if let Some(focused) = probe.focused {
            let mut reveal = RevealTarget::new(focused);
            content.operate_in(&mut tree.children, layout, renderer, &mut reveal);
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
