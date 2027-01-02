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
//! The window has no roots of its application's own (`NoMenus`): a chain of
//! panels that the application makes has tests, and an application, of its
//! own (`window::tests`). A menu that a part declares opens here.

use super::*;
use crate::popup::{FrozenClock, INFORMATION_DELAY};
use crate::toasts::{ToastEvent, Toasts};
use crate::window_layers::Layer;
use cosmic::iced::advanced::clipboard;
use cosmic::iced::advanced::renderer::Headless;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::window as native_window;
use cosmic::iced::{Point, touch};
use std::sync::LazyLock;
use std::time::Instant;

/// The icons of a menu's marks, which an application gives its window's
/// owner: the desktop theme's.
pub(crate) fn icon(name: &'static str) -> cosmic::widget::icon::Handle {
    cosmic::widget::icon::from_name(name).handle()
}

/// A control `width` by `height`, with nothing on it, that opens a menu: a
/// button of the kit's inside
pub(crate) fn opener(id: impl Into<Id>, width: f32, height: f32) -> Element<'static, Toggle> {
    blank(id, width, height, Some(Toggle))
}

/// A button of the kit's `width` by `height`, with nothing on it, which
/// publishes `message`. It is a stop for the keyboard also where there is none,
/// as a row of a menu is
pub(crate) fn blank<'a, M: Clone + 'a>(
    id: impl Into<Id>,
    width: f32,
    height: f32,
    message: Option<M>,
) -> Element<'a, M> {
    let space = cosmic::iced::widget::space().width(width).height(height);
    pressed(id, space, message)
}

/// As [`blank`], round `content`
pub(crate) fn pressed<'a, M: Clone + 'a>(
    id: impl Into<Id>,
    content: impl Into<Element<'a, M>>,
    message: Option<M>,
) -> Element<'a, M> {
    use crate::button::{ButtonLook, paint};
    let look = |state, theme: &Theme| paint(ButtonLook::Plain, false, None, state, theme);
    let button = crate::pressable::Pressable::new(content.into(), look);
    Element::new(button.id(id.into()).on_press_maybe(message).always_a_stop())
}

/// The key `key` goes down.
pub(crate) fn key_down(key: cosmic::iced::keyboard::key::Named) -> Event {
    use cosmic::iced::keyboard;
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: keyboard::Key::Named(key),
        key: keyboard::Key::Named(key),
        modifiers: keyboard::Modifiers::default(),
        // Each key has a place of its own on the keyboard
        physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Xkb(
            key as u32,
        )),
        location: keyboard::Location::Standard,
        text: None,
        repeat: false,
    })
}

/// The key of `letter` goes down, and types it.
pub(crate) fn typing(letter: char) -> Event {
    use cosmic::iced::keyboard;
    let text = cosmic::iced::core::SmolStr::new(letter.to_string());
    let key = keyboard::Key::Character(text.clone());
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        modifiers: keyboard::Modifiers::empty(),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        text: Some(text),
        repeat: false,
    })
}

/// The application's own menus of a window that has none: a type with no
/// value, so no chain can be open in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NoMenus {}

/// One window with a view mounted under its owner.
///
/// Every method that meets the view takes the function that builds it,
/// and builds it afresh, over the tree of widgets kept from the last time:
/// so a test can hand another function on another pass and see what the
/// window keeps for a view that changed (a tip that came or went).
pub(crate) struct Mounted {
    /// The delay before information shows passes only as the test says
    clock: FrozenClock,
    window: WindowUi<NoMenus>,
    renderer: Renderer,
    /// The tree of widgets, kept between builds as the runtime keeps it.
    cache: Option<user_interface::Cache>,
    cursor: mouse::Cursor,
    room: Size,
    theme: Theme,
    /// What stands over the view, an [`Over`] of the view's messages
    over: Box<dyn Any>,
    /// What stands at a passage of the view, an [`OverPopUp`] of the view's messages
    pop_up: Box<dyn Any>,
    /// The window's toasts, and the view's message for what becomes of them, a function to
    /// the type of the view's messages. There are none where that is another
    pub(crate) toasts: Toasts<&'static str>,
    heard: Box<dyn Any>,
    /// What was put on the clipboard last, by an event that was sent by itself
    pub(crate) copied: Clip,
    /// The view has an input that takes the keys that the window leaves
    is_protected: bool,
}

/// A clipboard that has what was written last
#[derive(Default)]
pub(crate) struct Clip(pub(crate) Option<String>);
impl Clipboard for Clip {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }
    fn write(&mut self, _: clipboard::Kind, text: String) {
        self.0 = Some(text);
    }
}

/// Makes the layer that covers a view, where there is one
type Over<M> = Box<dyn Fn() -> Option<Layer<'static, M>>>;
/// Makes the pop-up of a view, where there is one
type OverPopUp<M> = Box<dyn Fn() -> Option<crate::view::PopUp<'static, M>>>;

impl Mounted {
    /// A window `room` large, in front of the others, with the pointer outside it.
    pub(crate) fn new(room: Size) -> Self {
        let window = WindowUi::new(icon);
        window.set_focused_for_tests(true);
        Self {
            clock: FrozenClock::new(),
            window,
            renderer: crate::test_renderer::renderer(),
            cache: None,
            cursor: mouse::Cursor::Unavailable,
            room,
            theme: Theme::light(),
            over: Box::new(()),
            pop_up: Box::new(()),
            toasts: Toasts::new(),
            heard: Box::new(()),
            copied: Clip::default(),
            is_protected: false,
        }
    }

    /// A window whose view is covered by what `over` makes, where it makes something.
    /// It is asked each time that the view is
    pub(crate) fn covered_by<M: 'static>(
        mut self,
        over: impl Fn() -> Option<Layer<'static, M>> + 'static,
    ) -> Self {
        let over: Over<M> = Box::new(over);
        self.over = Box::new(over);
        self
    }

    /// A window with the pop-up that `pop_up` makes, where it makes one. It is asked each
    /// time that the view is
    pub(crate) fn with_pop_up<M: 'static>(
        mut self,
        pop_up: impl Fn() -> Option<crate::view::PopUp<'static, M>> + 'static,
    ) -> Self {
        let pop_up: OverPopUp<M> = Box::new(pop_up);
        self.pop_up = Box::new(pop_up);
        self
    }

    /// A window that shows its toasts ([`Self::toasts`]). `heard` is what the view is sent
    /// for what becomes of them
    pub(crate) fn toasting<M: 'static>(mut self, heard: fn(ToastEvent) -> M) -> Self {
        self.heard = Box::new(heard);
        self
    }

    /// A window that is hidden from the moment that `reader` says so of an event
    pub(crate) fn hidden_by(self, reader: crate::frames::SuspensionReader) -> Self {
        self.window.read_suspension(reader);
        self
    }

    /// A window whose view shows an input that takes the keys that the window leaves
    /// (`Mount::protected_keys`)
    pub(crate) fn protected(mut self) -> Self {
        self.is_protected = true;
        self
    }

    /// The window under `theme` from now on: it is in the light one until it is
    /// told another.
    pub(crate) fn under(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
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
            let over = self.over.downcast_ref::<Over<M>>();
            let root = root.over(over.and_then(|over| over()));
            let pop_up = self.pop_up.downcast_ref::<OverPopUp<M>>();
            let pop_up = pop_up.and_then(|pop_up| pop_up());
            let root = root.over(pop_up.map(|pop_up| pop_up.layer()));
            let root = root.protected_keys(self.is_protected);
            let root = match self.heard.downcast_ref::<fn(ToastEvent) -> M>() {
                Some(heard) => root.toasts(&self.toasts, *heard),
                None => root,
            };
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
        let mut clip = std::mem::take(&mut self.copied);
        let sent = self.mounted(view, |ui, renderer, cursor, published| {
            for event in events {
                let event = std::slice::from_ref(event);
                let _ = ui.update(event, cursor, renderer, &mut clip, published);
            }
        });
        self.copied = clip;
        sent.1
    }

    /// Let `time` go by on the window's clock. What waits for it is told by the next event.
    pub(crate) fn pass(&self, time: std::time::Duration) {
        self.clock.pass(time);
    }

    /// A frame now: how long from now the window asks to be drawn again, where it does.
    pub(crate) fn asks_for_a_frame_in<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Option<std::time::Duration> {
        let now = crate::popup::now();
        let asked = self.mounted(view, |ui, renderer, cursor, published| {
            let frame = Event::Window(native_window::Event::RedrawRequested(Instant::now()));
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            match ui
                .update(&[frame], cursor, renderer, clipboard, published)
                .0
            {
                user_interface::State::Updated { redraw_request, .. } => redraw_request,
                user_interface::State::Outdated => panic!("the view is laid out"),
            }
        });
        match asked.0 {
            native_window::RedrawRequest::At(at) => Some(at.saturating_duration_since(now)),
            _ => None,
        }
    }

    /// Whether nobody in the window took `event`, so that it goes on to the application
    pub(crate) fn leaves<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        event: Event,
    ) -> bool {
        self.mounted(view, |ui, renderer, cursor, published| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let (_, status) = ui.update(&[event], cursor, renderer, clipboard, published);
            status == [cosmic::iced::event::Status::Ignored]
        })
        .0
    }

    /// Deliver `events` as one batch, as a window does that was busy while they came.
    pub(crate) fn send_at_once<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        events: &[Event],
    ) -> Vec<M> {
        self.mounted(view, |ui, renderer, cursor, published| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let _ = ui.update(events, cursor, renderer, clipboard, published);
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

    /// What a finger does, with the pointer where the finger is, as the runtime
    /// has it.
    pub(crate) fn finger<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        does: touch::Event,
    ) -> Vec<M> {
        let (touch::Event::FingerPressed { position, .. }
        | touch::Event::FingerMoved { position, .. }
        | touch::Event::FingerLifted { position, .. }
        | touch::Event::FingerLost { position, .. }) = does;
        self.cursor = mouse::Cursor::Available(position);
        self.send(view, &[Event::Touch(does)])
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

    /// Move the pointer to `at`: the shape that the view gives it there.
    pub(crate) fn shape_at<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        at: Point,
    ) -> mouse::Interaction {
        self.cursor = mouse::Cursor::Available(at);
        self.mounted(view, |ui, renderer, cursor, published| {
            let moved = Event::Mouse(mouse::Event::CursorMoved { position: at });
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            match ui
                .update(&[moved], cursor, renderer, clipboard, published)
                .0
            {
                user_interface::State::Updated {
                    mouse_interaction, ..
                } => mouse_interaction,
                user_interface::State::Outdated => panic!("the view is laid out"),
            }
        })
        .0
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

    /// Press `button` at `at` and, after the view is built again, release it.
    /// The window then draws a frame, as after every event of a person's.
    pub(crate) fn press<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        at: Point,
        button: mouse::Button,
    ) -> Vec<M> {
        let mut sent = self.point(view, at);
        for event in [
            mouse::Event::ButtonPressed(button),
            mouse::Event::ButtonReleased(button),
        ] {
            sent.extend(self.send(view, &[Event::Mouse(event)]));
        }
        sent.extend(self.frame(view, Instant::now()));
        sent
    }

    /// Press the key `key`, and draw a frame.
    pub(crate) fn key<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        key: cosmic::iced::keyboard::key::Named,
    ) -> Vec<M> {
        let mut sent = self.send(view, &[key_down(key)]);
        sent.extend(self.frame(view, Instant::now()));
        sent
    }

    /// How long each of `events` takes in the view as it is laid out, with the pointer
    /// where it was moved last.
    pub(crate) fn times<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        events: &[Event],
    ) -> Vec<std::time::Duration> {
        let timed = self.mounted(view, |ui, renderer, mut cursor, published| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let times = events.iter().map(|event| {
                if let Event::Mouse(mouse::Event::CursorMoved { position }) = event {
                    cursor = mouse::Cursor::Available(*position);
                }
                let began = Instant::now();
                let _ = ui.update(
                    std::slice::from_ref(event),
                    cursor,
                    renderer,
                    clipboard,
                    published,
                );
                began.elapsed()
            });
            times.collect()
        });
        timed.0
    }

    /// Presses on what is read are all at one time from now on, however slow the machine is:
    /// one at the place of the press before it is always a double click.
    pub(crate) fn hold_the_clock(&self) {
        static THEN: LazyLock<Instant> = LazyLock::new(Instant::now);
        let clock = crate::reading::selecting::Clock(|| *THEN);
        self.window.context.reading.borrow_mut().clock = clock;
    }

    /// What is selected to be read, as it is copied.
    pub(crate) fn selected(&self) -> Option<String> {
        self.window.context.reading.borrow().words()
    }

    /// The source of the menu that is open, where a part declares it.
    pub(crate) fn open_menu(&self) -> Option<Id> {
        let declared = self.window.declared()?;
        Some(declared.source().clone())
    }

    /// The box of the row labelled `label` in the open menu's root card.
    pub(crate) fn menu_row(&self, label: &str) -> Option<Rectangle> {
        let namespace = format!("declared-{:?}", self.open_menu()?);
        let key = crate::menu_surface::row_key(label, false, 0);
        self.shown(&crate::menu_surface::row_id(&namespace, &[], key))
    }

    /// The box of the source `id` as last laid out, where it is shown.
    pub(crate) fn shown(&self, id: &Id) -> Option<Rectangle> {
        self.window.anchors().visible(id)
    }

    /// The open menu's root card as last laid out, without its shadow.
    pub(crate) fn menu_card(&self) -> Option<Rectangle> {
        let shadow = crate::popup_surface::shadow_padding();
        let surface = *self.window.anchors().surfaces().first()?;
        Some(Rectangle {
            x: surface.x + shadow.left,
            y: surface.y + shadow.top,
            width: surface.width - shadow.left - shadow.right,
            height: surface.height - shadow.top - shadow.bottom,
        })
    }

    /// Give the keyboard's focus to the control whose box is `at`, as Tab does
    /// on its way through a view, and say the box that has it then. A press by
    /// pointer does not move the focus.
    pub(crate) fn focus_at<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        at: Rectangle,
    ) -> Option<Rectangle> {
        struct Focus(Rectangle);
        impl Operation for Focus {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                _: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                if bounds == self.0 {
                    state.focus();
                } else {
                    state.unfocus();
                }
            }
        }
        self.operate(view, &mut Focus(at));
        self.focused(view)
    }

    /// Go on to the next control as Tab does, or `back` as Shift+Tab does, and
    /// say the box of the one that has the focus then.
    pub(crate) fn tab<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        back: bool,
    ) -> Option<Rectangle> {
        let mut step: Box<dyn Operation> = if back {
            Box::new(operation::focusable::focus_previous())
        } else {
            Box::new(operation::focusable::focus_next())
        };
        loop {
            self.operate(view, &mut *step);
            match step.finish() {
                operation::Outcome::Chain(next) => step = next,
                operation::Outcome::None | operation::Outcome::Some(()) => break,
            }
        }
        self.focused(view)
    }

    /// The box of the control that has the keyboard's focus.
    pub(crate) fn focused<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Option<Rectangle> {
        let mut probe = crate::focus::FocusProbe::default();
        self.operate(view, &mut probe);
        probe.focused_bounds()
    }

    /// What is wrong in the menus of the view last built.
    pub(crate) fn menu_mistakes(&self) -> Vec<MenuMistake> {
        self.window.menu_mistakes()
    }

    /// Let the delay before information shows pass, with the pointer where
    /// it is. It passes in no other way, however slow the machine is
    /// ([`FrozenClock`]).
    pub(crate) fn wait<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<M> {
        self.clock.pass(INFORMATION_DELAY);
        self.frame(view, Instant::now())
    }

    /// Run `operation` over the view.
    pub(crate) fn operate<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        operation: &mut dyn Operation,
    ) {
        self.mounted(view, |ui, renderer, _, _| ui.operate(renderer, operation));
    }

    /// The window as it is drawn now, in its theme: `room` rows of pixels,
    /// four bytes each. A frame is delivered first, as the runtime delivers
    /// one before it draws.
    pub(crate) fn drawn<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<u8> {
        let size = Size::new(self.room.width as u32, self.room.height as u32);
        self.drawing(view, |renderer, theme| {
            renderer.screenshot(size, 1.0, theme.cosmic().bg_color().into())
        })
    }

    /// The words that the window draws, each text with what is seen of its box.
    pub(crate) fn words_drawn<M: Clone + 'static>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
    ) -> Vec<(Rectangle, String)> {
        use cosmic::iced::advanced::graphics::Text;
        use cosmic::iced::advanced::graphics::text::cosmic_text;
        self.drawing(view, |renderer, _| {
            #[cfg(feature = "spinner-gpu")]
            let Renderer::Secondary(renderer) = renderer else {
                panic!("the tests draw without a GPU");
            };
            let texts = renderer.layers().iter().flat_map(|layer| &layer.text);
            let said = |buffer: &cosmic_text::Buffer| {
                let lines = buffer.lines.iter().map(|line| line.text());
                lines.collect::<Vec<_>>().join(" ")
            };
            let texts = texts.flat_map(|item| item.as_slice()).filter_map(|text| {
                let (bounds, words) = match text {
                    Text::Paragraph { paragraph, .. } => {
                        (text.visible_bounds()?, said(paragraph.upgrade()?.buffer()))
                    }
                    Text::Cached { content, .. } => (text.visible_bounds()?, content.clone()),
                    Text::Editor { .. } => (text.visible_bounds()?, String::from("an editor's")),
                    // It tells its clip alone
                    Text::Raw { raw, .. } => {
                        let buffer = raw.buffer.upgrade()?;
                        let run = buffer.layout_runs().next()?;
                        let line = Size::new(run.line_w, run.line_height);
                        (Rectangle::new(raw.position, line), said(&buffer))
                    }
                };
                (!words.trim().is_empty()).then_some((bounds, words))
            });
            texts.collect()
        })
    }

    /// The window drawn, and `then` run on what it was drawn with.
    fn drawing<M: Clone + 'static, T>(
        &mut self,
        view: &dyn Fn() -> Element<'static, M>,
        then: impl FnOnce(&mut Renderer, &Theme) -> T,
    ) -> T {
        let theme = self.theme.clone();
        self.mounted(view, |ui, renderer, cursor, published| {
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
            then(renderer, &theme)
        })
        .0
    }

    /// What the window's card says of a part whose box is `part`, in pixels: the
    /// window under that box while the pointer rests on it. So two parts of one
    /// box, with nothing under them, are told apart by what is said of them.
    pub(crate) fn said_of<M: Clone + 'static>(
        view: &dyn Fn() -> Element<'static, M>,
        room: Size,
        part: Rectangle,
    ) -> Vec<u8> {
        let mut window = Self::new(room);
        window.frame(view, Instant::now());
        window.point(view, part.center());
        window.wait(view);
        let above = (part.y + part.height).ceil() as usize * room.width as usize * 4;
        window.drawn(view).split_off(above)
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
