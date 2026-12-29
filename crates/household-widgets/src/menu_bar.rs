// SPDX-License-Identifier: GPL-3.0-only

//! A window's menu bar (household rule 2): its top menus' titles where there
//! is room, and one three-bar menu in their place where there is not, never
//! both. The layout engine chooses between the two forms from the titles as
//! they are drawn, so no app states a width at which the bar folds.
//!
//! Each title, and the three-bar button, is a [`trigger`](crate::window::trigger)
//! of a root of the window's one chain; the app provides the menus' panels for
//! those roots as for any other ([`WindowUi::chain`](crate::window::WindowUi::chain)).
//! The bar keeps the conventions of a menu bar:
//!
//! - a press on a title opens its menu, and a press on the open menu's title
//!   closes it;
//! - while one of its menus is open, the pointer moving onto another title
//!   opens that one instead;
//! - Left and Right move to the neighbouring menus, wrapping at the ends
//!   (the app gives each menu's root panel [`MenuBar::lateral`]);
//! - Escape closes the innermost open menu, and the title has the focus once
//!   the last has closed;
//! - the titles are ordinary focusable controls: Enter or Space opens a menu
//!   from the keyboard, with its first row the keyboard's target;
//! - F10 opens the first menu, its first row the keyboard's target, and
//!   closes it again; there are no Alt+letter mnemonics.

use crate::forward::InChild;
use crate::layout::{self as engine, Child, Level, Stage};
use crate::pressable::{Ink, Paint, Pressable, Said, State};
use crate::spacing::{SPACE_XS, SPACE_XXXS, control_height};
use crate::text_style::TextStyle;
use crate::window::{Entry, Toggle, UiEvent};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Padding, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};

/// The space beside a title's words
const TITLE_SIDES: f32 = SPACE_XS;

/// A window's menu bar: its menus' titles and the roots they open, in order.
pub struct MenuBar<R> {
    namespace: String,
    menus: Vec<(String, R)>,
    open: Option<R>,
}

impl<R: Clone + PartialEq + 'static> MenuBar<R> {
    /// `menus` are the titles and the roots of the window's chain they
    /// open. A title is in the `Interface` style of the type scale
    /// ([`TextStyle`]), as a menu's rows are. Ids are made under
    /// `namespace`, which tells apart two bars of one window.
    pub fn new(namespace: impl Into<String>, menus: Vec<(String, R)>) -> Self {
        Self {
            namespace: namespace.into(),
            menus,
            open: None,
        }
    }

    /// The root open in the window now, if any: its title is drawn open,
    /// and the pointer reaching another title while one of this bar's menus
    /// is open opens that title's menu.
    pub fn open(mut self, open: Option<R>) -> Self {
        self.open = open;
        self
    }

    /// The id of the title of menu `index`: its menu's root panel anchors at it.
    pub fn title_id(namespace: &str, index: usize) -> Id {
        Id::new(format!("{namespace}:menu-bar:{index}"))
    }

    /// The previous and next menus of `root`, for its root panel's
    /// [`Panel::lateral`](crate::popup::Panel::lateral): Left and Right wrap
    /// at the ends of the bar. None for a root this bar does not open.
    pub fn neighbours(menus: &[R], root: &R) -> Option<(R, R)> {
        let at = menus.iter().position(|menu| menu == root)?;
        let count = menus.len();
        let previous = menus.get((at + count - 1) % count)?;
        let next = menus.get((at + 1) % count)?;
        Some((previous.clone(), next.clone()))
    }

    /// [`Self::neighbours`] as the messages a root panel's Left and Right
    /// publish, for the chain `request` asks for
    pub fn lateral<M>(
        menus: &[R],
        request: &crate::window::ChainRequest<'_, R>,
    ) -> Option<(UiEvent<R, M>, UiEvent<R, M>)> {
        let (previous, next) = Self::neighbours(menus, request.root())?;
        Some((
            request.open(previous, Entry::Keyboard),
            request.open(next, Entry::Keyboard),
        ))
    }

    /// The bar's titles in a row, the form where there is room
    pub fn titles<'a, M: 'a>(&self) -> Child<'a, M> {
        let roots: Vec<R> = self.menus.iter().map(|(_, root)| root.clone()).collect();
        let switching = self.open.as_ref().is_some_and(|open| roots.contains(open));
        let children = self
            .menus
            .iter()
            .enumerate()
            .map(|(index, (label, root))| {
                let id = Self::title_id(&self.namespace, index);
                let open = self.open.as_ref() == Some(root);
                let (label, root) = (label.clone(), root.clone());
                engine::child(move |_| {
                    let title = title(
                        id.clone(),
                        root.clone(),
                        label.clone(),
                        open,
                        switching && !open,
                    );
                    // F10 opens the first menu
                    if index == 0 {
                        crate::window::first_menu(root.clone(), title)
                    } else {
                        title
                    }
                })
            })
            .collect();
        engine::row_child(children, SPACE_XXXS)
    }

    /// The bar in the window: its titles where they fit, else `collapsed`,
    /// the app's three-bar button opening one menu of all of them. Only as
    /// wide as the form shown. The three-bar button is declared with
    /// [`first_menu`](crate::window::first_menu), as the first title is, so
    /// that F10 opens the menu the bar shows first.
    pub fn view<'a, M: 'a>(self, collapsed: Child<'a, M>) -> Element<'a, M> {
        let forms = engine::forms(vec![
            (Level::Preferred, self.titles()),
            (Level::Strong, collapsed),
        ]);
        engine::stages(vec![
            Stage::new(Level::Preferred, forms.clone()),
            Stage::new(Level::Strong, forms),
        ])
        .width(Length::Shrink)
        .into()
    }
}

/// One title: a button a control high that opens its root's menu.
/// `switch`: another of the bar's menus is open, and the pointer reaching this
/// title opens this one instead
fn title<'a, M: 'a, R: Clone + PartialEq + 'static>(
    id: Id,
    root: R,
    label: String,
    open: bool,
    switch: bool,
) -> Element<'a, M> {
    let words = TextStyle::Interface.text(label.clone()).into();
    let button = Pressable::new(words, move |state, theme| title_paint(open, state, theme))
        .id(id.clone())
        .padding(Padding::from([0.0, TITLE_SIDES]))
        .height(Length::Fixed(control_height()))
        .on_press_maybe(Some(Toggle))
        .said(Said {
            name: Some(label),
            ..Said::default()
        });
    Element::new(Title {
        root: root.clone(),
        switch,
        content: crate::window::trigger(id, root, Element::new(button)),
    })
}

/// A title has the hover wash under the pointer and while its menu is `open`.
/// Its words are drawn as the header draws its controls' icons: in the accent,
/// faded while the window is behind others
fn title_paint(open: bool, state: State, theme: &Theme) -> Paint {
    let washed = open || matches!(state, State::Hovered | State::Pressed);
    Paint {
        background: washed.then(|| theme.cosmic().icon_button.hover.into()),
        overlay: None,
        text: Ink::HolderIcons,
        icon: Ink::HolderIcons,
        border: None,
        corners: theme.cosmic().radius_s(),
    }
}

/// While another of its bar's menus is open, the pointer moving on to a title
/// opens its own menu in that one's place
struct Title<'a, M, R> {
    root: R,
    /// Another of the bar's menus is open now
    switch: bool,
    content: Element<'a, M>,
}

impl<M, R: Clone + 'static> Widget<M, Theme, Renderer> for Title<'_, M, R> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if self.switch
            && matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
            && cursor.is_over(layout.bounds())
        {
            crate::window::queue_open(self.root.clone(), Entry::Pointer);
        }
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
    }
}

#[cfg(test)]
#[path = "menu_bar_tests.rs"]
mod tests;
