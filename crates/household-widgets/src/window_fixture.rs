// SPDX-License-Identifier: GPL-3.0-only

//! A window for the kit's tests: one owner (`WindowUi`) that a view is
//! mounted under, as an application mounts what it shows.
//!
//! What a part declares of its window (a tip today, a menu when menus are
//! attached surfaces of a view) is carried out by the window's owner, and
//! outside one it does nothing. A view laid out alone (`View::shown`, a
//! `UserInterface` built over the view itself) has no owner, so a test
//! that sends a view an event, or that says what the window's card shows,
//! runs under this one. It is the application's side of the owner written
//! once: the view is built again for every delivery of events, as the
//! runtime builds it after every message; what the window publishes of
//! its own is given back to it (`WindowUi::apply`); and what the view
//! published is what the test is handed.
//!
//! The window has no menus (`NoMenus`): a chain of panels is an
//! application's, and the tests of those have an application of their own
//! (`window::tests`).

use super::*;
use crate::popup::INFORMATION_DELAY;
use cosmic::iced::Point;
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::window as native_window;
use std::time::Instant;

/// The icons of a menu's marks, which an application gives its window's
/// owner: the desktop theme's.
pub(crate) fn icon(name: &'static str) -> cosmic::widget::icon::Handle {
    cosmic::widget::icon::from_name(name).handle()
}

/// The menus of a window that has none: a type with no value, so no chain
/// can be open in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NoMenus {}

/// One window with a view mounted under its owner.
///
/// Every method that meets the view takes the function that builds it,
/// and builds it afresh, over the tree of widgets kept from the last time:
/// so a test can hand another function on another pass and see what the
/// window keeps for a view that changed (a tip that came or went).
pub(crate) struct Mounted {
    window: WindowUi<NoMenus>,
    renderer: Renderer,
    /// The tree of widgets, kept between builds as the runtime keeps it.
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    room: Size,
}

impl Mounted {
    /// A window `room` large, with the pointer outside it.
    pub(crate) fn new(room: Size) -> Self {
        Self {
            window: WindowUi::new(icon),
            renderer: crate::test_renderer::renderer(),
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            room,
        }
    }

    /// The window is resized to `room`, as a person drags its edge: the
    /// next build of the view is laid out in it.
    pub(crate) fn resize(&mut self, room: Size) {
        self.room = room;
    }

    /// The view built and mounted, and `with` run on its user interface.
    /// What the window's owner published while it ran is applied to the
    /// window afterwards; what the view published is returned after
    /// `with`'s own result.
    fn mounted<M: Clone + 'static, T>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        with: impl FnOnce(
            &mut UserInterface<'_, UiEvent<NoMenus, M>, Theme, Renderer>,
            &mut Renderer,
            mouse::Cursor,
            &mut Vec<UiEvent<NoMenus, M>>,
        ) -> T,
    ) -> (T, Vec<M>) {
        let mut published = Vec::new();
        let result = {
            let root = self.window.mount(view(), Vec::new(), |message| message);
            let cache = self.cache.take().unwrap_or_default();
            let mut ui = UserInterface::build(root, self.room, cache, &mut self.renderer);
            let result = with(&mut ui, &mut self.renderer, self.cursor, &mut published);
            self.cache = Some(ui.into_cache());
            result
        };
        assert!(current().is_none(), "no window stays current");
        let mut sent = Vec::new();
        for event in published {
            match event {
                UiEvent::Internal(action) => self.window.apply(action),
                UiEvent::Application(message) => sent.push(message),
            }
        }
        (result, sent)
    }

    /// Deliver `events` to the view, one at a time, and return what it
    /// sent its application.
    pub(crate) fn send<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        events: &[Event],
    ) -> Vec<M> {
        self.mounted(view, |ui, renderer, cursor, published| {
            for event in events {
                let _ = ui.update(
                    std::slice::from_ref(event),
                    cursor,
                    renderer,
                    &mut cosmic::iced::advanced::clipboard::Null,
                    published,
                );
            }
        })
        .1
    }

    /// A frame at `at`: the window's clock moves to it.
    pub(crate) fn frame<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        at: Instant,
    ) -> Vec<M> {
        self.send(
            view,
            &[Event::Window(native_window::Event::RedrawRequested(at))],
        )
    }

    /// Move the pointer to `at`.
    pub(crate) fn point<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        at: Point,
    ) -> Vec<M> {
        self.cursor = mouse::Cursor::Available(at);
        self.send(
            view,
            &[Event::Mouse(mouse::Event::CursorMoved { position: at })],
        )
    }

    /// Press the left button where the pointer is and, after the view is
    /// built again, release it.
    pub(crate) fn click<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<M> {
        let mut sent = self.send(
            view,
            &[Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            ))],
        );
        sent.extend(self.send(
            view,
            &[Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            ))],
        ));
        sent
    }

    /// Let the delay before information shows pass, with the pointer where
    /// it is.
    pub(crate) fn wait<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<M> {
        self.frame(view, Instant::now() + INFORMATION_DELAY)
    }

    /// Run `operation` over the view.
    pub(crate) fn operate<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        operation: &mut dyn Operation,
    ) {
        self.mounted(view, |ui, renderer, _, _| ui.operate(renderer, operation));
    }

    /// The window as it is drawn now, in the light theme: `room` rows of
    /// pixels, four bytes each. A frame is delivered first, as the runtime
    /// delivers one before it draws.
    pub(crate) fn drawn<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<u8> {
        let size = Size::new(self.room.width as u32, self.room.height as u32);
        self.mounted(view, |ui, renderer, cursor, published| {
            let theme = Theme::light();
            let colour = theme.cosmic().on_bg_color().into();
            let style = renderer::Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            };
            let _ = ui.update(
                &[Event::Window(native_window::Event::RedrawRequested(
                    Instant::now(),
                ))],
                cursor,
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                published,
            );
            ui.draw(renderer, &theme, &style, cursor);
            renderer.screenshot(size, 1.0, theme.cosmic().bg_color().into())
        })
        .0
    }

    /// The keyboard goes to `source`, as a list's navigation tells the
    /// window (`Anchors::keyboard_target`).
    pub(crate) fn target(&self, source: &Id) {
        self.window.anchors().keyboard_target(source);
    }

    /// What the window's one information card is shown for now: the
    /// rectangle it is attached to, which is what its source draws where
    /// that is known and the source's own box otherwise
    /// (`Anchors::information_anchor`). `None` while the card is not
    /// shown.
    pub(crate) fn informing(&self) -> Option<Rectangle> {
        let anchors = self.window.anchors();
        anchors
            .hovered()
            .filter(|source| anchors.information_visible(source))
            .and_then(|source| anchors.information_anchor(&source))
    }

    /// The source the pointer or the keyboard is on, shown yet or not.
    pub(crate) fn hovered(&self) -> Option<Id> {
        self.window.anchors().hovered()
    }
}
