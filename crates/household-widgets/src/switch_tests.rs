// SPDX-License-Identifier: GPL-3.0-only

//! The switch: its look against libcosmic's own toggler, and what it does
//! line by line of the table in `switch.rs`.
//!
//! The real widgets are drawn with iced's headless tiny-skia renderer and
//! the pixels read, as household-test's painter does. libcosmic's toggler
//! lives on here alone, as the reference ([`reference`]): the kit's switch
//! was that toggler until 24 Dec 2026, and is to look as it did.

use crate::test_renderer::renderer;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cosmic::cosmic_theme::{ThemeBuilder, palette::Srgb as Palette};
use cosmic::iced::advanced::renderer::{self, Headless, Style};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, clipboard, layout, overlay};
use cosmic::iced::runtime::user_interface::{self, Cache, UserInterface};
use cosmic::iced::{
    Color, Event, Length, Point, Rectangle, Size, Vector, event, keyboard, mouse, touch, window,
};
use cosmic::widget::settings;
use cosmic::{Element, Theme, theme, widget};
use household_tones::{Srgb, muted_accent, on_muted};

use crate::spacing::toggle_height;
use crate::text_style::TextStyle;
use crate::text_style::tests::WithInterfaceSize;
use crate::view::InterfaceSize;
use crate::{SwitchItem, Toggler, muted_colours, switch, switch_maybe, toggler};

type Message = bool;
type Rgb = [u8; 3];

const SIZE: Size = Size::new(240.0, 48.0);
/// The switch is at the window's top left; 52 x 26 (twice and once the
/// toggle height), its knob 22 px square, 2 px in
const ON_FILL: Point = Point::new(10.0, 13.0);
const OFF_FILL: Point = Point::new(42.0, 13.0);

/// What was drawn, and the messages published on the way
pub(crate) struct Shot {
    pub(crate) rgba: Vec<u8>,
    messages: Vec<Message>,
}

impl Shot {
    fn at(&self, at: Point) -> Rgb {
        let i = (at.y as usize * SIZE.width as usize + at.x as usize) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }
}

/// `build`'s widget at the window's top left in `theme` on black, with the
/// pointer at `pointer`, after `events`
fn draw(
    build: impl Fn() -> Element<'static, Message>,
    theme: &Theme,
    pointer: Option<Point>,
    events: &[Event],
) -> Shot {
    draw_with_text(Color::WHITE, build, theme, pointer, events)
}

/// [`draw`], where a text with no colour of its own is drawn in `text`
fn draw_with_text(
    text: Color,
    build: impl Fn() -> Element<'static, Message>,
    theme: &Theme,
    pointer: Option<Point>,
    events: &[Event],
) -> Shot {
    let mut renderer = renderer();
    let cursor = pointer.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
    let mut messages = Vec::new();
    let mut cache = Cache::default();
    // Drawn twice, the first not kept, as household-test's painter does
    for pass in 0..2 {
        let element = widget::container(build())
            .width(Length::Fill)
            .height(Length::Fill);
        let mut ui = UserInterface::build(element, SIZE, cache, &mut renderer);
        if pass == 0 {
            for event in events {
                let _ = ui.update(
                    std::slice::from_ref(event),
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
            }
        }
        let style = Style {
            text_color: text,
            ..Style::default()
        };
        ui.draw(&mut renderer, theme, &style, cursor);
        cache = ui.into_cache();
    }
    let rgba = renderer.screenshot(
        cosmic::iced::Size::new(SIZE.width as u32, SIZE.height as u32),
        1.0,
        Color::BLACK,
    );
    Shot { rgba, messages }
}

/// libcosmic's switch, laid out a toggle high ([`toggle_height`]) and twice
/// as wide, the 2:1 shape libcosmic's 48 x 24 switch has, in place of that
/// fixed size: 52 x 26 at the default interface size. libcosmic lays its
/// switch out as the label, then the gap, then a 48 x 24 box, and draws the
/// knob from the box it is given, 2 px inside its edge: this puts the
/// larger box in the same place, and the label centred beside it. Layout
/// only; the tree, drawing, animation and events are libcosmic's
struct Sized<'a, M> {
    content: Element<'a, M>,
}

impl<M> Widget<M, Theme, cosmic::Renderer> for Sized<'_, M> {
    forward_widget!(M, Theme, cosmic::Renderer; children, diff, size, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &cosmic::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        // libcosmic's children: the label, then the switch
        let [label, _] = node.children() else {
            return node;
        };
        let toggle = toggle_height();
        let height = label.size().height.max(toggle);
        let gap = node.children()[1].bounds().x - label.size().width;
        let label = label
            .clone()
            .move_to(Point::new(0.0, (height - label.size().height) / 2.0));
        let switch_at = Point::new(label.size().width + gap, (height - toggle) / 2.0);
        let switch = layout::Node::new(Size::new(2.0 * toggle, toggle)).move_to(switch_at);
        layout::Node::with_children(
            Size::new(switch_at.x + 2.0 * toggle, height),
            vec![label, switch],
        )
    }
}

/// libcosmic's toggler as the household had it: at the household's size
/// ([`Sized`]), on in the muted accent, its label in the `Interface` style
/// and `SPACE_XS` before the switch. It reserves the gap also where there is
/// no label, so it is given one only with a label
fn reference(on: bool, label: Option<&str>, enabled: bool) -> Element<'static, Message> {
    let style = TextStyle::Interface;
    let mut toggler = widget::toggler(on)
        .class(theme::Toggler::accent(|t: &Theme| muted_colours(t).0))
        .text_size(style.size())
        .text_line_height(style.line_height())
        .font(style.font())
        .text_shaping(style.shaping())
        .on_toggle_maybe(enabled.then_some(|on| on));
    if let Some(label) = label {
        toggler = toggler
            .label(label.to_string())
            .spacing(crate::spacing::SPACE_XS);
    }
    Element::new(Sized {
        content: toggler.into(),
    })
}

/// The kit's switch, to stand beside [`reference`]
fn ours(on: bool, label: Option<&str>, enabled: bool) -> Element<'static, Message> {
    toggler(on)
        .label(label.map(str::to_string))
        .on_toggle_maybe(enabled.then_some(|on| on))
        .into()
}

/// A click at `at`: the pointer there, pressed and released
fn click(at: Point) -> Vec<Event> {
    vec![
        Event::Mouse(mouse::Event::CursorMoved { position: at }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]
}

/// A custom theme, light or dark, with the accent `rgb`
fn theme_with(dark: bool, [r, g, b]: Rgb) -> Theme {
    let builder = if dark {
        ThemeBuilder::dark()
    } else {
        ThemeBuilder::light()
    };
    let accent = Palette::new(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    Theme::custom(Arc::new(builder.accent(accent).build()))
}

/// Juliet's reference pairs for orange (`sheets/muted-toggles.png`): the
/// mode's accent, and its muted accent as she gave it
fn themes() -> [(Theme, Rgb, Srgb, bool); 2] {
    [
        (
            theme_with(false, [0x7f, 0x24, 0x00]),
            [0x7f, 0x24, 0x00],
            Srgb::hex(0x954b33),
            false,
        ),
        (
            theme_with(true, [0xff, 0x9f, 0x7d]),
            [0xff, 0x9f, 0x7d],
            Srgb::hex(0xd7876d),
            true,
        ),
    ]
}

fn distance(a: Rgb, b: Rgb) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
}

fn rgb8(colour: Srgb) -> Rgb {
    colour.to_rgb8()
}

#[test]
fn an_on_switch_is_filled_with_the_muted_accent() {
    for (theme, accent, reference, dark) in themes() {
        let [r, g, b] = accent;
        let expected = muted_accent(Srgb::from_rgb8(r, g, b), dark);
        let shot = draw(|| switch(true, |on| on), &theme, None, &[]);
        let fill = shot.at(ON_FILL);
        assert!(
            distance(fill, rgb8(expected)) <= 1,
            "dark {dark}: {fill:?} is not household_tones' {:?}",
            rgb8(expected)
        );
        assert!(
            distance(fill, rgb8(reference)) <= 2,
            "dark {dark}: {fill:?} is not Juliet's {:?}",
            rgb8(reference)
        );
        // What libcosmic draws, which the switch must not be
        let libcosmic = draw(
            || widget::toggler(true).on_toggle(|on| on).into(),
            &theme,
            None,
            &[],
        )
        .at(ON_FILL);
        assert!(
            distance(libcosmic, accent) <= 1,
            "the reference: {libcosmic:?}"
        );
        assert!(distance(fill, accent) > 2);
    }
}

#[test]
fn muted_colours_are_household_tones() {
    for (theme, accent, _, dark) in themes() {
        let [r, g, b] = accent;
        let muted = muted_accent(Srgb::from_rgb8(r, g, b), dark);
        let (fill, on) = muted_colours(&theme);
        assert_eq!([fill.r, fill.g, fill.b], [muted.r, muted.g, muted.b]);
        let on_expected = on_muted(muted);
        assert_eq!(
            [on.r, on.g, on.b],
            [on_expected.r, on_expected.g, on_expected.b]
        );
    }
}

/// The switch looks as it did when it was libcosmic's toggler: every pixel
/// is the same, off and on, at rest, with the pointer over the track, and
/// disabled, in light and dark, with a label of one line and without, at
/// every interface size.
///
/// The one difference is a disabled switch's label, which is grey now: the
/// frames are the same once libcosmic's is given that grey for its text.
///
/// What this holds is the switch at rest, in the software renderer, at a
/// scale of 1, for two opaque accents in each mode (the orange pair's and
/// the default theme's) and a label of one line. It says nothing of a
/// slide, of a label that wraps, of a fractional scale, of the renderer on
/// the graphics card, or of an accent that can be seen through; and the
/// hovered fill is composed by household-tones' `over` here and by the
/// theme's own there, which agree on these accents and are not proved to
/// agree on every one.
#[test]
fn it_looks_as_libcosmics_did() {
    let [(light, ..), (dark, ..)] = themes();
    let themes = [
        ("orange, light", light),
        ("orange, dark", dark),
        ("default, light", Theme::light()),
        ("default, dark", Theme::dark()),
    ];
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        for (accent, theme) in &themes {
            for label in [None, Some("Pointer")] {
                // In the track, off the knob at either end
                let before = label.map_or(0.0, |label| {
                    TextStyle::Interface.width_of(label).ceil() + crate::spacing::SPACE_XS
                });
                let track = Point::new(before + toggle_height(), 13.0);
                for on in [false, true] {
                    for (state, enabled, pointer) in [
                        ("rest", true, None),
                        ("hovered", true, Some(track)),
                        ("disabled", false, None),
                    ] {
                        let said = format!("{size:?}, {accent}, {label:?}, on {on}, {state}");
                        let mine = draw(|| ours(on, label, enabled), theme, pointer, &[]);
                        let theirs = |text| {
                            draw_with_text(
                                text,
                                || reference(on, label, enabled),
                                theme,
                                pointer,
                                &[],
                            )
                        };
                        let as_it_was = theirs(Color::WHITE);
                        if enabled || label.is_none() {
                            assert!(mine.rgba == as_it_was.rgba, "{said}: the frames differ");
                        } else {
                            let grey = crate::look::disabled_text(theme);
                            assert!(mine.rgba == theirs(grey).rgba, "{said}: the label's grey");
                            assert!(mine.rgba != as_it_was.rgba, "{said}: the label is grey");
                        }
                        assert_ne!(mine.at(track), [0, 0, 0], "{said}: nothing was drawn");
                        if state == "hovered" {
                            let rest = draw(|| ours(on, label, true), theme, None, &[]);
                            assert_ne!(mine.at(track), rest.at(track), "{said}: no hover");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_click_publishes_the_new_state() {
    let (theme, ..) = &themes()[0];
    for on in [false, true] {
        let at = Some(OFF_FILL);
        let shot = draw(|| switch(on, |on| on), theme, at, &click(OFF_FILL));
        assert_eq!(shot.messages, [!on]);
        let shot = draw(
            || switch_maybe(on, Some(|on| on)),
            theme,
            at,
            &click(OFF_FILL),
        );
        assert_eq!(shot.messages, [!on]);
    }
}

#[test]
fn a_disabled_switch_publishes_nothing() {
    let (theme, ..) = &themes()[0];
    let shot = draw(
        || switch_maybe(true, None::<fn(bool) -> Message>),
        theme,
        Some(ON_FILL),
        &click(ON_FILL),
    );
    assert!(shot.messages.is_empty());
}

/// `.toggler` and `.switch` on a settings item
#[test]
fn a_settings_row_flips_as_libcosmics() {
    let ours = |on: bool| -> Element<'static, Message> {
        widget::list_column()
            .add(settings::item::builder("Autosave").switch(on, |on| on))
            .into()
    };
    let libcosmic = |on: bool| -> Element<'static, Message> {
        widget::list_column()
            .add(settings::item::builder("Autosave").toggler(on, |on| on))
            .into()
    };
    let (theme, ..) = &themes()[0];
    let on_the_row = Point::new(40.0, 20.0);
    let on_the_control = Point::new(205.0, 20.0);
    for on in [false, true] {
        for at in [on_the_row, on_the_control] {
            let mine = draw(|| ours(on), theme, Some(at), &click(at));
            let theirs = draw(|| libcosmic(on), theme, Some(at), &click(at));
            assert_eq!(mine.messages, theirs.messages, "at {at:?}");
            assert_eq!(mine.messages, [!on], "at {at:?}");
        }
    }
}

#[test]
fn a_disabled_settings_row_publishes_nothing() {
    let (theme, ..) = &themes()[0];
    let shot = draw(
        || {
            widget::list_column()
                .add(
                    settings::item::builder("Autosave")
                        .switch_maybe(true, None::<fn(bool) -> Message>),
                )
                .into()
        },
        theme,
        Some(Point::new(40.0, 20.0)),
        &click(Point::new(40.0, 20.0)),
    );
    assert!(shot.messages.is_empty());
}

/// Juliet, 22 Nov 2026: "Let's go for 26px for everything": the switch is
/// 26 tall and keeps its 2:1 shape, with and without a label
#[test]
fn the_switch_is_toggle_height_and_twice_as_wide() {
    let renderer = renderer();
    let size = |mut element: Element<'static, Message>| {
        let mut tree = Tree::new(element.as_widget());
        element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0)),
        )
    };
    assert_eq!(crate::spacing::toggle_height(), 26.0);
    let bare = size(switch(true, |on| on));
    assert_eq!(bare.size(), Size::new(52.0, 26.0));
    let gap = crate::spacing::SPACE_XS;
    let node = size(
        toggler(false)
            .label("Pointer".to_string())
            .on_toggle(|on| on)
            .into(),
    );
    let [label, switch] = node.children() else {
        panic!("a label and a switch")
    };
    assert_eq!(switch.size(), Size::new(52.0, 26.0));
    assert_eq!(switch.bounds().x, label.size().width + gap);
    assert_eq!(
        node.size().height,
        26.0,
        "the label is centred against the switch"
    );
    assert_eq!(label.bounds().y, (26.0 - label.size().height) / 2.0);
    // The knob is 22 px and drawn 2 px in, whole pixels
    let on = draw(
        || switch_of(true),
        &theme_with(false, [0x00, 0x66, 0xcc]),
        None,
        &[],
    );
    let off = draw(
        || switch_of(false),
        &theme_with(false, [0x00, 0x66, 0xcc]),
        None,
        &[],
    );
    assert_ne!(
        on.at(Point::new(51.0 - 3.0, 13.0)),
        off.at(Point::new(51.0 - 3.0, 13.0))
    );
    assert_eq!(
        on.at(Point::new(60.0, 13.0)),
        [0, 0, 0],
        "nothing beyond 52 px"
    );
    assert_eq!(
        on.at(Point::new(26.0, 26.0)),
        [0, 0, 0],
        "nothing below 26 px"
    );
}

fn switch_of(on: bool) -> Element<'static, Message> {
    switch(on, |on| on)
}

// A switch's label is in the Interface style, at every interface size: the
// style's line high and the style's width wide. The switch beside it stays
// its own size, and the two are centred on each other whichever is higher.
#[test]
fn a_switchs_label_is_in_the_interface_style_at_every_interface_size() {
    let renderer = renderer();
    let size = |mut element: Element<'static, Message>| {
        let mut tree = Tree::new(element.as_widget());
        element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0)),
        )
    };
    let style = TextStyle::Interface;
    let mut widths = Vec::new();
    // A toggle's height at each size, the Interface line and 6, and the
    // switch twice as wide
    for (interface, toggle) in [
        (InterfaceSize::Fourteen, 26.0),
        (InterfaceSize::Sixteen, 28.0),
        (InterfaceSize::Eighteen, 30.0),
    ] {
        let _size = WithInterfaceSize::set(interface);
        assert_eq!(toggle, style.line() + 6.0);
        let node = size(
            toggler(false)
                .label("Toward a Wave".to_string())
                .on_toggle(|on| on)
                .into(),
        );
        let [label, switch] = node.children() else {
            panic!("a label and a switch")
        };
        assert_eq!(label.size().height, style.line(), "{interface:?}");
        assert_eq!(
            label.size().width,
            style.width_of("Toward a Wave"),
            "{interface:?}"
        );
        assert_eq!(
            switch.size(),
            Size::new(2.0 * toggle, toggle),
            "{interface:?}"
        );
        assert_eq!(node.size().height, toggle, "{interface:?}");
        assert_eq!(label.bounds().y, 3.0);
        assert_eq!(switch.bounds().y, 0.0);
        widths.push(label.size().width);
    }
    assert!(
        widths.windows(2).all(|pair| pair[0] < pair[1]),
        "a label is wider at a larger interface size: {widths:?}"
    );
}

// A switch's label is in the style's font, which is the toolkit's interface
// font and not the renderer's default: with another interface font the
// label is as wide as the style measures it in that font, which is not as
// wide as in the renderer's.
#[test]
fn a_switchs_label_is_in_the_styles_font() {
    use crate::text_style::tests::WithFont;
    let renderer = renderer();
    let label_width = || {
        let mut element: Element<'static, Message> = toggler(false)
            .label("Toward a Wave".to_string())
            .on_toggle(|on| on)
            .into();
        let mut tree = Tree::new(element.as_widget());
        let node = element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0)),
        );
        node.children()[0].size().width
    };
    let regular = label_width();
    let _font = WithFont::set(cosmic::iced::Font {
        weight: cosmic::iced::font::Weight::Bold,
        ..cosmic::font::default()
    });
    let bold = label_width();
    assert_eq!(bold, TextStyle::Interface.width_of("Toward a Wave"));
    assert!(bold > regular, "{bold} {regular}");
}

// ---------------------------------------------------------------------------
// What a switch does (the table in `switch.rs`), in a window of the kit's

/// Which switch published, and the value it asked for
pub(crate) type Flip = (&'static str, bool);

/// A window with switches in it, mounted by its owner as an application's
/// is, so that the frame policy is the real one. The view is built anew for
/// every event, as iced does after a message, and what the widgets remember
/// is kept
pub(crate) struct Window {
    owner: crate::window::WindowUi<()>,
    renderer: cosmic::Renderer,
    cache: Option<Cache>,
    theme: Theme,
    pointer: Option<Point>,
    view: Box<dyn Fn() -> Element<'static, Flip>>,
}

/// What came of an event
pub(crate) struct Heard {
    pub(crate) messages: Vec<Flip>,
    pub(crate) captured: bool,
    /// Whether the window asked for a frame
    pub(crate) frame: bool,
    cursor: mouse::Interaction,
}

type Mounted<'a> = UserInterface<'a, crate::window::UiEvent<(), Flip>, Theme, cosmic::Renderer>;

impl Window {
    /// A window in front
    pub(crate) fn new(view: impl Fn() -> Element<'static, Flip> + 'static) -> Self {
        let owner = crate::window::WindowUi::new(crate::window::fixture::icon);
        owner.set_focused_for_tests(true);
        let [(theme, ..), _] = themes();
        let mut window = Self {
            owner,
            renderer: renderer(),
            cache: None,
            theme,
            pointer: None,
            view: Box::new(view),
        };
        // The first frame, in which nothing has changed yet
        window.frame(Instant::now());
        window
    }

    /// The application's next view
    pub(crate) fn show(&mut self, view: impl Fn() -> Element<'static, Flip> + 'static) {
        self.view = Box::new(view);
    }

    fn with<R>(
        &mut self,
        act: impl FnOnce(&mut Mounted<'_>, &mut cosmic::Renderer, mouse::Cursor) -> R,
    ) -> R {
        let cursor = self
            .pointer
            .map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available);
        let root: Element<'_, crate::window::UiEvent<(), Flip>> = self
            .owner
            .mount((self.view)(), Vec::new(), |message| message)
            .into();
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, SIZE, cache, &mut self.renderer);
        let done = act(&mut ui, &mut self.renderer, cursor);
        self.cache = Some(ui.into_cache());
        done
    }

    pub(crate) fn send(&mut self, event: Event) -> Heard {
        match &event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => self.pointer = Some(*position),
            Event::Mouse(mouse::Event::CursorLeft) => self.pointer = None,
            Event::Touch(
                touch::Event::FingerPressed { position, .. }
                | touch::Event::FingerMoved { position, .. }
                | touch::Event::FingerLifted { position, .. },
            ) => self.pointer = Some(*position),
            _ => {}
        }
        self.with(|ui, renderer, cursor| {
            let mut messages = Vec::new();
            let (state, statuses) = ui.update(
                &[event],
                cursor,
                renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            let user_interface::State::Updated {
                redraw_request,
                mouse_interaction,
                ..
            } = state
            else {
                panic!("nothing here makes the interface out of date");
            };
            Heard {
                messages: messages
                    .into_iter()
                    .filter_map(|message| match message {
                        crate::window::UiEvent::Application(flip) => Some(flip),
                        crate::window::UiEvent::Internal(_) => None,
                    })
                    .collect(),
                captured: statuses.contains(&event::Status::Captured),
                frame: redraw_request != window::RedrawRequest::Wait,
                cursor: mouse_interaction,
            }
        })
    }

    pub(crate) fn move_to(&mut self, at: Point) -> Heard {
        self.send(Event::Mouse(mouse::Event::CursorMoved { position: at }))
    }
    pub(crate) fn press(&mut self) -> Heard {
        self.send(Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        )))
    }
    fn release(&mut self) -> Heard {
        self.send(Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        )))
    }
    /// The window goes behind others, or comes back
    pub(crate) fn front(&mut self, front: bool) -> Heard {
        self.send(Event::Window(if front {
            window::Event::Focused
        } else {
            window::Event::Unfocused
        }))
    }
    /// A frame drawn at `now`: whether it asks for another
    pub(crate) fn frame(&mut self, now: Instant) -> bool {
        self.send(Event::Window(window::Event::RedrawRequested(now)))
            .frame
    }

    /// The toolkit's own Tab
    pub(crate) fn tab(&mut self) {
        self.with(|ui, renderer, _| {
            let mut operation: Box<dyn Operation> = Box::new(operation::focusable::focus_next());
            loop {
                ui.operate(renderer, operation.as_mut());
                match operation.finish() {
                    operation::Outcome::Chain(next) => operation = next,
                    _ => break,
                }
            }
        });
    }

    /// Of each stop, in order, whether it has the focus, and its box
    fn stops(&mut self) -> Vec<(bool, Rectangle)> {
        #[derive(Default)]
        struct Stops(Vec<(bool, Rectangle)>);
        impl Operation for Stops {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }
            fn focusable(
                &mut self,
                _: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                self.0.push((state.is_focused(), bounds));
            }
        }
        let mut stops = Stops::default();
        self.operate(&mut stops);
        stops.0
    }

    /// Runs `operation` over the view
    pub(crate) fn operate(&mut self, operation: &mut dyn Operation) {
        self.with(|ui, renderer, _| ui.operate(renderer, operation));
    }

    pub(crate) fn focused(&mut self) -> Vec<bool> {
        self.stops()
            .into_iter()
            .map(|(focused, _)| focused)
            .collect()
    }

    pub(crate) fn draw(&mut self) -> Shot {
        let theme = self.theme.clone();
        let rgba = self.with(|ui, renderer, cursor| {
            let style = Style {
                text_color: Color::WHITE,
                ..Style::default()
            };
            ui.draw(renderer, &theme, &style, cursor);
            renderer.screenshot(
                Size::new(SIZE.width as u32, SIZE.height as u32),
                1.0,
                Color::BLACK,
            )
        });
        Shot {
            rgba,
            messages: Vec::new(),
        }
    }

    /// Where the knob is: its first whole pixel from the left, along the
    /// middle of a switch at the window's top left
    fn knob(&mut self) -> usize {
        let knob: Color = self.theme.cosmic().palette.neutral_2.into();
        let knob = Srgb::new(knob.r, knob.g, knob.b).to_rgb8();
        let shot = self.draw();
        (0..52)
            .find(|&x| distance(shot.at(Point::new(x as f32, 13.0)), knob) <= 1)
            .expect("a knob")
    }
}

/// A switch that says which it is when it publishes
fn named(name: &'static str, on: bool, enabled: bool) -> Toggler<'static, Flip> {
    toggler(on).on_toggle_maybe(enabled.then_some(move |on| (name, on)))
}

/// One switch at the window's top left, 52 by 26
fn one(on: bool) -> Window {
    Window::new(move || named("one", on, true).into())
}

/// On the switch of [`one`], and off it
const ON_IT: Point = Point::new(20.0, 13.0);
const OFF_IT: Point = Point::new(200.0, 40.0);

pub(crate) fn key(key: keyboard::Key, modifiers: keyboard::Modifiers, repeat: bool) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat,
    })
}

/// The space bar, as the toolkit sends it: a character
pub(crate) fn space() -> keyboard::Key {
    keyboard::Key::Character(" ".into())
}
pub(crate) fn enter() -> keyboard::Key {
    keyboard::Key::Named(keyboard::key::Named::Enter)
}
pub(crate) fn alone() -> keyboard::Modifiers {
    keyboard::Modifiers::empty()
}

fn finger(at: Point) -> [Event; 3] {
    finger_of(1, at)
}

/// Finger `id` at `at`: down, lifted, lost
fn finger_of(id: u64, at: Point) -> [Event; 3] {
    let id = touch::Finger(id);
    [
        Event::Touch(touch::Event::FingerPressed { id, position: at }),
        Event::Touch(touch::Event::FingerLifted { id, position: at }),
        Event::Touch(touch::Event::FingerLost { id, position: at }),
    ]
}

/// A press and a release on it publish the other value, once, and both are
/// captured; so do a finger's
#[test]
fn a_press_and_a_release_on_it_turn_it() {
    for on in [false, true] {
        let mut window = one(on);
        window.move_to(ON_IT);
        let pressed = window.press();
        assert!(pressed.captured && pressed.messages.is_empty());
        let released = window.release();
        assert!(released.captured);
        assert_eq!(released.messages, [("one", !on)]);

        let [down, up, _] = finger(ON_IT);
        assert!(window.send(down).captured);
        let up = window.send(up);
        assert!(up.captured);
        assert_eq!(up.messages, [("one", !on)]);
    }
}

/// A drag that ends over a switch does not turn it, and a press on it that
/// ends elsewhere is over
#[test]
fn a_release_counts_only_where_the_press_began() {
    let mut window = one(false);
    let nothing = |window: &mut Window, said: &str| {
        let heard = window.release();
        assert!(heard.messages.is_empty() && !heard.captured, "{said}");
    };
    window.move_to(ON_IT);
    nothing(&mut window, "a release with no press");
    window.move_to(OFF_IT);
    assert!(!window.press().captured, "a press elsewhere is not its own");
    window.move_to(ON_IT);
    nothing(&mut window, "a press that began elsewhere");
    window.press();
    window.move_to(OFF_IT);
    nothing(&mut window, "released elsewhere");
    window.move_to(ON_IT);
    nothing(&mut window, "the press was over");
}

/// A finger that comes down on a switch and scrolls is lost, as the
/// scrolling region tells its content; and a pointer can leave the window
/// with the button down. Neither leaves a press for a later drag to end
#[test]
fn a_lost_finger_and_a_pointer_that_leaves_end_the_press() {
    let [down, up, lost] = finger(ON_IT);
    let left = Event::Mouse(mouse::Event::CursorLeft);
    let button_down = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let button_up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    // Each press is let go by what began it, back on the switch: that turns it
    // where the press is not over, as a finger's is not when the mouse leaves
    for (down, ends, up, turns) in [
        (down.clone(), lost, up.clone(), false),
        (down, left.clone(), up, true),
        (button_down, left, button_up, false),
    ] {
        let mut window = one(false);
        window.move_to(ON_IT);
        assert!(window.send(down.clone()).captured);
        assert!(window.send(ends.clone()).messages.is_empty());
        window.move_to(ON_IT);
        let up = window.send(up);
        assert_eq!(!up.messages.is_empty(), turns, "{down:?}, then {ends:?}");
    }
}

/// A widget that takes no room and captures the events `takes` picks: what
/// stands before a switch, or over it, and has an event first
struct Taker {
    takes: fn(&Event) -> bool,
}

impl Widget<Flip, Theme, cosmic::Renderer> for Taker {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, _: &mut Tree, _: &cosmic::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::ZERO)
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &cosmic::Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Flip>,
        _: &Rectangle,
    ) {
        if (self.takes)(event) {
            shell.capture_event();
        }
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut cosmic::Renderer,
        _: &Theme,
        _: &Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
}

/// A switch that is off, after a [`Taker`] in a row: it hears every event,
/// and those the other takes as captured
fn after_a_taker(takes: fn(&Event) -> bool) -> Element<'static, Flip> {
    widget::row::with_children(vec![
        Element::new(Taker { takes }),
        named("one", false, true).into(),
    ])
    .into()
}

/// What another widget has captured is not the switch's: a key or a press
/// does nothing to it, and a release says nothing. The press is over all the
/// same, and a press takes the keyboard's focus
#[test]
fn an_event_another_widget_took_is_not_acted_on() {
    let is_key = |event: &Event| matches!(event, Event::Keyboard(_));
    let mut window = Window::new(move || after_a_taker(is_key));
    window.tab();
    for named_key in [space(), enter()] {
        let heard = window.send(key(named_key, alone(), false));
        assert!(heard.messages.is_empty());
    }

    let is_press = |event: &Event| {
        matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        )
    };
    let mut window = Window::new(move || after_a_taker(is_press));
    window.tab();
    window.move_to(ON_IT);
    window.press();
    assert_eq!(window.focused(), [false], "the focus is dropped");
    assert!(window.release().messages.is_empty(), "no press began");

    // The release alone is taken: this press ends with no message, and the
    // next release, which is free, finds none
    let mut window = one(false);
    window.show(move || after_a_taker(|_| false));
    window.move_to(ON_IT);
    window.press();
    window.show(move || {
        after_a_taker(|event| matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_))))
    });
    assert!(window.release().messages.is_empty(), "a release taken");
    window.show(move || after_a_taker(|_| false));
    assert!(window.release().messages.is_empty(), "the press was over");
}

/// A layer over the switch takes the release, and iced hands it no further:
/// the switch does not hear that its press is over. The next press says so,
/// wherever it is, and the drag that follows it does not turn the switch
#[test]
fn a_press_ends_an_earlier_one_whose_release_never_came() {
    let under = |takes: fn(&Event) -> bool| {
        cosmic::iced::widget::Stack::with_children(vec![
            named("one", false, true).into(),
            Element::new(Taker { takes }),
        ])
        .into()
    };
    let is_release = |event: &Event| matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_)));
    let mut window = Window::new(move || under(is_release));
    window.move_to(ON_IT);
    assert!(window.press().captured);
    assert!(window.release().messages.is_empty(), "it was not heard");
    window.show(move || under(|_| false));
    window.move_to(OFF_IT);
    window.press();
    window.move_to(ON_IT);
    assert!(
        window.release().messages.is_empty(),
        "a drag from elsewhere"
    );
}

/// A press is ended by what began it: a finger that was down elsewhere and
/// is lifted, or lost, leaves another finger's press as it is, and so does
/// the mouse's button
#[test]
fn a_press_is_ended_by_the_finger_that_began_it() {
    let [_, other_lifted, other_lost] = finger_of(2, OFF_IT);
    let button = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    for other in [other_lifted, other_lost, button] {
        let mut window = one(false);
        let [other_down, ..] = finger_of(2, OFF_IT);
        let [down, up, _] = finger(ON_IT);
        window.send(other_down);
        assert!(window.send(down).captured);
        assert!(window.send(other.clone()).messages.is_empty());
        assert_eq!(window.send(up).messages, [("one", true)], "after {other:?}");
    }
}

/// A second finger that comes down while the first holds the switch, beside
/// it or on it, leaves the first one's press as it is and begins none of its
/// own: one message, when the first is lifted. It drops the keyboard's focus
/// as every press does
#[test]
fn a_second_finger_leaves_the_first_ones_press() {
    for at in [OFF_IT, ON_IT] {
        let mut window = one(false);
        let [down, up, _] = finger(ON_IT);
        let [other_down, other_up, _] = finger_of(2, at);
        assert!(window.send(down).captured);
        window.tab();
        assert!(window.send(other_down).messages.is_empty());
        assert_eq!(window.focused(), [false], "a second finger at {at:?}");
        assert!(window.send(other_up).messages.is_empty(), "at {at:?}");
        assert_eq!(window.send(up).messages, [("one", true)], "at {at:?}");
    }
}

/// Space and Enter turn the switch that has the focus. Held, the key is
/// still the switch's and does nothing more; with a modifier it is another
/// key, and is passed on
#[test]
fn space_and_enter_turn_the_switch_that_has_the_focus() {
    for named_key in [space(), enter()] {
        let mut window = one(false);
        let send = |window: &mut Window, modifiers, repeat| {
            let heard = window.send(key(named_key.clone(), modifiers, repeat));
            (heard.messages, heard.captured)
        };
        assert_eq!(
            send(&mut window, alone(), false),
            (vec![], false),
            "{named_key:?} without the focus"
        );
        window.tab();
        assert_eq!(
            send(&mut window, alone(), false),
            (vec![("one", true)], true),
            "{named_key:?}"
        );
        assert_eq!(
            send(&mut window, alone(), true),
            (vec![], true),
            "{named_key:?} held"
        );
        for modifier in [
            keyboard::Modifiers::CTRL,
            keyboard::Modifiers::ALT,
            keyboard::Modifiers::SHIFT,
            keyboard::Modifiers::LOGO,
        ] {
            assert_eq!(
                send(&mut window, modifier, false),
                (vec![], false),
                "{named_key:?} with {modifier:?}"
            );
        }
        let other = window.send(key(keyboard::Key::Character("a".into()), alone(), false));
        assert!(other.messages.is_empty() && !other.captured);
    }
}

/// Tab stops at each switch that can be turned and passes the disabled one,
/// and the frame that shows it is asked for
#[test]
fn tab_stops_at_every_switch_but_a_disabled_one() {
    let mut window = Window::new(|| {
        widget::row::with_children(vec![
            named("first", false, true).into(),
            named("disabled", false, false).into(),
            named("last", false, true).into(),
        ])
        .into()
    });
    assert_eq!(window.focused(), [false, false]);
    for (focused, name) in [([true, false], "first"), ([false, true], "last")] {
        window.tab();
        assert_eq!(window.focused(), focused);
        // An operation can ask for no frame, so the outline waits for the
        // next event the switch hears. This stands for that event; for a
        // person who presses Tab it is the key's release
        let moved = window.move_to(OFF_IT);
        assert!(moved.frame, "a frame for the outline on {name}");
        assert!(!window.move_to(OFF_IT).frame, "and one is enough");
        let turned = window.send(key(space(), alone(), false));
        assert_eq!(turned.messages, [(name, true)]);
    }
}

/// A press takes the keyboard's focus from a switch, on it and elsewhere
#[test]
fn a_press_anywhere_drops_the_focus() {
    for at in [ON_IT, OFF_IT] {
        let mut window = one(false);
        window.move_to(at);
        window.tab();
        window.move_to(at);
        assert_eq!(window.focused(), [true]);
        let pressed = window.press();
        assert_eq!(window.focused(), [false], "a press at {at:?}");
        assert!(pressed.frame, "a frame without the outline, at {at:?}");
        let [down, ..] = finger(at);
        window.tab();
        window.send(down);
        assert_eq!(window.focused(), [false], "a finger at {at:?}");
    }
}

/// The whole of it is the target: over the words too the track is hovered
/// and the pointer is a hand, and a frame is asked as the pointer comes and
/// as it goes. A disabled one does none of this
#[test]
fn the_label_is_part_of_the_target() {
    let labelled = |enabled| {
        move || {
            named("one", true, enabled)
                .label("Pointer".to_string())
                .into()
        }
    };
    let on_the_word = Point::new(10.0, 13.0);
    let in_the_track = Point::new(
        TextStyle::Interface.width_of("Pointer").ceil() + 12.0 + 10.0,
        13.0,
    );
    let mut window = Window::new(labelled(true));
    let rest = window.draw().at(in_the_track);
    let over = window.move_to(on_the_word);
    assert!(over.frame);
    assert_eq!(over.cursor, mouse::Interaction::Pointer);
    let hovered = window.draw().at(in_the_track);
    assert_ne!(hovered, rest);
    assert!(!window.move_to(in_the_track).frame, "still over it");
    assert_eq!(window.draw().at(in_the_track), hovered);
    let gone = window.move_to(OFF_IT);
    assert!(gone.frame);
    assert_eq!(gone.cursor, mouse::Interaction::default());
    assert_eq!(window.draw().at(in_the_track), rest);
    // A press on the words turns it
    window.move_to(on_the_word);
    window.press();
    assert_eq!(window.release().messages, [("one", false)]);

    let mut disabled = Window::new(labelled(false));
    let rest = disabled.draw().at(in_the_track);
    let over = disabled.move_to(on_the_word);
    assert!(!over.frame);
    assert_eq!(over.cursor, mouse::Interaction::default());
    assert_eq!(disabled.draw().at(in_the_track), rest);
}

/// A disabled switch hears nothing
#[test]
fn a_disabled_switch_does_nothing() {
    let mut window = Window::new(|| named("one", false, false).into());
    window.move_to(ON_IT);
    let [down, up, _] = finger(ON_IT);
    for event in [down, up, key(space(), alone(), false)] {
        let heard = window.send(event);
        assert!(heard.messages.is_empty() && !heard.captured);
    }
    assert!(!window.press().captured);
    assert!(window.release().messages.is_empty());
    assert!(window.focused().is_empty(), "no stop");
}

/// Disabled, a switch forgets a press that has begun, and it is over when the
/// switch is enabled again. The focus it had it keeps
#[test]
fn a_switch_disabled_and_enabled_again_has_its_focus_and_no_press() {
    let mut window = one(false);
    let on_and_off = |window: &mut Window| {
        window.show(|| named("one", false, false).into());
        window.move_to(ON_IT);
        window.show(|| named("one", false, true).into());
    };
    window.tab();
    assert_eq!(window.focused(), [true]);
    on_and_off(&mut window);
    assert_eq!(window.focused(), [true]);
    window.press();
    on_and_off(&mut window);
    assert!(window.release().messages.is_empty());
}

// ---------------------------------------------------------------------------
// The keyboard's outline

/// A stroke on the track's own edge, and on a fill it would not show on a
/// white one inside it. The colours are written out: the household's dark
/// tone is #525252 in light and #d0d0d0 in dark, and white is added on the
/// two fills of the light theme and on neither of the dark one
#[test]
fn the_outline_is_on_the_track() {
    const WHITE: Rgb = [0xff; 3];
    let [(light, ..), (dark, ..)] = themes();
    for (theme, on, edge, inside) in [
        (&light, false, [0x52; 3], WHITE),
        (&light, true, [0x52; 3], WHITE),
        (&dark, false, [0xd0; 3], [0x80; 3]),
        (&dark, true, [0xd0; 3], [0xd7, 0x87, 0x6d]),
    ] {
        let said = format!("dark {}, on {on}", theme.cosmic().is_dark);
        let mut window = one(on);
        window.theme = theme.clone();
        let rest = window.draw();
        let boxes = |window: &mut Window| {
            let [(_, bounds)] = window.stops()[..] else {
                panic!("one switch")
            };
            bounds
        };
        let before = boxes(&mut window);
        window.tab();
        let focused = window.draw();
        assert_eq!(boxes(&mut window), before, "{said}: no room taken");
        // Down from the middle of the top edge, and up from the bottom one:
        // the ends are round, and a pixel there is part stroke, part fill
        for (outer, inner) in [
            (Point::new(26.0, 0.0), Point::new(26.0, 1.0)),
            (Point::new(26.0, 25.0), Point::new(26.0, 24.0)),
        ] {
            for (at, wanted) in [(outer, edge), (inner, inside)] {
                let found = focused.at(at);
                assert!(
                    distance(found, wanted) <= 1,
                    "{said}: {found:?} at {at:?}, not {wanted:?}"
                );
                assert_ne!(rest.at(at), WHITE, "{said}: only with the focus");
            }
        }
        for (x, y) in (0..240).flat_map(|x| (0..48).map(move |y| (x, y))) {
            if x >= 52 || y >= 26 {
                let at = Point::new(x as f32, y as f32);
                assert_eq!(focused.at(at), [0; 3], "{said}: nothing outside it");
            }
        }

        // Behind others it does not show, and it is back with the window
        let behind = window.front(false);
        assert!(behind.frame, "{said}: a frame without it");
        assert!(window.draw().rgba == rest.rgba, "{said}: none behind");
        let back = window.front(true);
        assert!(back.frame, "{said}: a frame with it");
        assert!(window.draw().rgba == focused.rgba, "{said}: back again");
    }
    // One without the focus asks for nothing
    let mut window = one(false);
    assert!(!window.front(false).frame);
}

// ---------------------------------------------------------------------------
// The slide

/// The knob's first pixel at the off end and at the on end
const OFF_END: usize = 2;
const ON_END: usize = 28;

/// An instant no frame of the window's own is asked for after, whatever the
/// computer is doing: the tests' frames are dated from it
fn noon() -> Instant {
    Instant::now() + Duration::from_secs(60)
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Halfway at half the time, at its end at 200 ms, and no frame after that.
/// The value changes from outside, with no press: the slide does not ask
/// who changed it
#[test]
fn the_knob_slides_in_200_ms() {
    for (on, from, to) in [(true, OFF_END, ON_END), (false, ON_END, OFF_END)] {
        let mut window = one(!on);
        assert_eq!(window.knob(), from);
        window.show(move || named("one", on, true).into());
        assert!(window.move_to(OFF_IT).frame, "a frame to start it");
        let noon = noon();
        assert!(window.frame(noon));
        assert_eq!(window.knob(), from);
        assert!(window.frame(noon + ms(100)));
        assert_eq!(window.knob(), 15, "halfway");
        assert!(window.frame(noon + ms(199)));
        assert!(!window.frame(noon + ms(200)), "no frame after the end");
        assert_eq!(window.knob(), to);
        assert!(!window.frame(noon + ms(216)));
        assert_eq!(window.knob(), to);
    }
}

/// Turned back on its way, the knob turns round where it is, and is back in
/// the time it took to come
#[test]
fn a_slide_turned_back_turns_where_it_is() {
    let mut window = one(false);
    window.show(|| named("one", true, true).into());
    let noon = noon();
    window.frame(noon);
    window.frame(noon + ms(80));
    let there = window.knob();
    // 2 + 26 x ease(0.4), and its first whole pixel
    assert_eq!(there, 11);
    window.show(|| named("one", false, true).into());
    window.move_to(OFF_IT);
    assert_eq!(window.knob(), there, "as it turns");
    assert!(window.frame(noon + ms(90)));
    assert_eq!(window.knob(), there, "in the frame after");
    assert!(window.frame(noon + ms(130)));
    assert!((OFF_END..there).contains(&window.knob()));
    assert!(!window.frame(noon + ms(171)));
    assert_eq!(window.knob(), OFF_END);
}

/// The window's owner refuses a slide's frames while the window is behind
/// others: a knob on its way is put at its end in the frame being drawn,
/// and one that turns there does not slide
#[test]
fn a_window_behind_ends_the_slide() {
    let mut window = one(false);
    window.show(|| named("one", true, true).into());
    let noon = noon();
    window.frame(noon);
    assert!(window.frame(noon + ms(100)));
    assert_eq!(window.knob(), 15);
    window.front(false);
    assert!(!window.frame(noon + ms(110)));
    assert_eq!(window.knob(), ON_END);
    window.show(|| named("one", false, true).into());
    assert!(window.move_to(OFF_IT).frame, "a frame for the new value");
    assert!(!window.frame(noon + ms(300)));
    assert_eq!(window.knob(), OFF_END);
}

/// While the window is hidden its owner refuses the frame that would start
/// a slide: the knob is at its end when the window is shown again, and does
/// not slide then for a change nobody saw
#[test]
fn a_value_changed_in_a_hidden_window_does_not_slide_later() {
    let mut window = one(false);
    window.owner.set_suspended_for_tests(true);
    window.show(|| named("one", true, true).into());
    assert!(!window.move_to(OFF_IT).frame);
    window.owner.set_suspended_for_tests(false);
    assert!(!window.frame(noon()), "no slide");
    assert_eq!(window.knob(), ON_END);
}

/// A click on a settings row's title turns its switch from outside, and the
/// knob slides
#[test]
fn a_click_on_a_settings_rows_title_slides_the_knob() {
    let row = |on| {
        move || {
            widget::list_column()
                .add(settings::item::builder("Autosave").switch(on, |on| ("row", on)))
                .into()
        }
    };
    let title = Point::new(40.0, 20.0);
    let mut window = Window::new(row(false));
    window.move_to(title);
    window.press();
    assert_eq!(window.release().messages, [("row", true)]);
    window.move_to(OFF_IT);
    let before = window.draw();
    window.show(row(true));
    let noon = noon();
    assert!(window.frame(noon));
    let start = window.draw();
    assert!(window.frame(noon + ms(100)), "the knob is on its way");
    let half = window.draw();
    assert!(!window.frame(noon + ms(200)));
    let end = window.draw();
    assert!(start.rgba != before.rgba, "the fill changes at once");
    assert!(half.rgba != start.rgba && end.rgba != half.rgba);
}

// ---------------------------------------------------------------------------
// The layout of a label

/// The switch `element` laid out in a room `width` wide: its size, and its
/// label's box and its track's
fn laid_out(toggler: Toggler<'static, Flip>, width: f32) -> (Size, Rectangle, Rectangle) {
    let renderer = renderer();
    let mut element: Element<'static, Flip> = toggler.into();
    let mut tree = Tree::new(element.as_widget());
    let limits = layout::Limits::new(Size::ZERO, Size::new(width, 400.0));
    let node = element
        .as_widget_mut()
        .layout(&mut tree, &renderer, &limits);
    let [label, track] = node.children() else {
        panic!("a label and a track")
    };
    (node.size(), label.bounds(), track.bounds())
}

const LONG: &str = "Show the names of hidden files in every list of files";

/// In a narrow room the words wrap beside the track, and the track is in
/// the middle of their height
#[test]
fn a_long_label_wraps_beside_the_track() {
    let label = || named("one", false, true).label(LONG.to_string());
    let (size, words, track) = laid_out(label(), 200.0);
    let line = TextStyle::Interface.line();
    assert!(words.height >= 2.0 * line, "{words:?}");
    assert!(words.width <= 200.0 - 52.0 - 12.0, "{words:?}");
    assert!(size.width <= 200.0);
    assert_eq!(size.height, words.height);
    assert_eq!(words.y, 0.0);
    assert_eq!(track.size(), Size::new(52.0, 26.0));
    assert_eq!(track.y, (words.height - 26.0) / 2.0);
    assert_eq!(track.x, words.width + 12.0);
}

/// Given all the room, the track is at the end of it, whether the words are
/// short or wrap; a switch with no label is its track
#[test]
fn a_switch_that_fills_has_its_track_at_the_end() {
    for (words, width) in [("Pointer", 400.0), (LONG, 200.0)] {
        let switch = named("one", false, true)
            .label(words.to_string())
            .width(Length::Fill);
        let (size, words, track) = laid_out(switch, width);
        assert_eq!(size.width, width);
        assert_eq!(track.x, width - 52.0);
        assert_eq!(words.x, 0.0);
        assert!(words.width <= width - 52.0 - 12.0);
    }
    let mut window = Window::new(|| named("one", false, true).width(Length::Fill).into());
    let [(_, bounds)] = window.stops()[..] else {
        panic!("one switch")
    };
    assert_eq!(bounds.size(), Size::new(52.0, 26.0));
}

/// In a room narrower than the label, the gap and the track, the switch is
/// as wide as the room and never narrower than its track, and the track is
/// at its end and inside it, whatever width was asked for
#[test]
fn a_switch_in_a_narrow_room_has_its_track_inside_it() {
    for (asked, room, wide) in [
        (Length::Fill, 40.0, 52.0),
        (Length::Fixed(40.0), 400.0, 52.0),
        (Length::Shrink, 40.0, 52.0),
        (Length::Shrink, 60.0, 60.0),
    ] {
        let switch = named("one", false, true)
            .label("Pointer".to_string())
            .width(asked);
        let (size, words, track) = laid_out(switch, room);
        let said = format!("{asked:?} in {room}");
        assert_eq!(size.width, wide, "{said}");
        assert_eq!(track.x, wide - 52.0, "{said}");
        // The words are left no width here, and wrap at every letter: the
        // switch is as high as they are
        assert_eq!(words.width, 0.0, "{said}");
        assert_eq!(
            words.height,
            "Pointer".len() as f32 * TextStyle::Interface.line(),
            "{said}"
        );
        assert_eq!(size.height, words.height, "{said}");
    }
}

// ---------------------------------------------------------------------------
// Assistive technology

#[cfg(feature = "a11y")]
mod accessibility {
    use super::*;
    use iced_accessibility::A11yNode;
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, Role, Toggled, TreeId};

    /// A view kept as iced keeps it, by hand: the toolkit's own keeper of
    /// views gives its nodes only in a build with a feature the kit does not
    /// turn on
    struct View {
        build: Box<dyn Fn() -> Element<'static, Flip>>,
        tree: Tree,
    }

    impl View {
        fn new(build: impl Fn() -> Element<'static, Flip> + 'static) -> Self {
            let tree = Tree::new(build().as_widget());
            let build = Box::new(build);
            Self { build, tree }
        }

        /// The next view, laid out, and what `act` finds in it
        fn next<R>(
            &mut self,
            act: impl FnOnce(&mut Element<'static, Flip>, &mut Tree, Layout<'_>) -> R,
        ) -> R {
            let renderer = renderer();
            let mut element = (self.build)();
            self.tree.diff(element.as_widget_mut());
            let limits = layout::Limits::new(Size::ZERO, SIZE);
            let node = element
                .as_widget_mut()
                .layout(&mut self.tree, &renderer, &limits);
            act(&mut element, &mut self.tree, Layout::new(&node))
        }

        fn nodes(&mut self) -> Vec<A11yNode> {
            self.next(|element, tree, layout| {
                let nodes =
                    element
                        .as_widget()
                        .a11y_nodes(layout, tree, mouse::Cursor::Unavailable);
                (nodes.root().iter().chain(nodes.children()))
                    .cloned()
                    .collect()
            })
        }

        /// The messages that come of `event`
        fn send(&mut self, event: &Event) -> Vec<Flip> {
            let renderer = renderer();
            self.next(|element, tree, layout| {
                let mut messages = Vec::new();
                element.as_widget_mut().update(
                    tree,
                    event,
                    layout,
                    mouse::Cursor::Unavailable,
                    &renderer,
                    &mut clipboard::Null,
                    &mut Shell::new(&mut messages),
                    &Rectangle::with_size(SIZE),
                );
                messages
            })
        }
    }

    fn labelled(on: bool, enabled: bool) -> Element<'static, Flip> {
        named("one", on, enabled)
            .label("Pointer".to_string())
            .into()
    }

    /// One node each: a switch, its value, its name, its box, whether it is
    /// disabled. The label's words are its name and no node of their own
    #[test]
    fn a_switch_is_one_node_with_its_name_and_value() {
        for (on, enabled, view) in [
            (false, true, (|| labelled(false, true)) as fn() -> _),
            (true, true, || labelled(true, true)),
            (true, false, || labelled(true, false)),
        ] {
            let nodes = View::new(view).nodes();
            let [node] = &nodes[..] else {
                panic!("one node, not {nodes:?}")
            };
            let node = node.node();
            assert_eq!(node.role(), Role::Switch);
            assert_eq!(node.label(), Some("Pointer"));
            assert_eq!(node.toggled(), Some(Toggled::from(on)));
            assert_eq!(node.is_disabled(), !enabled);
            assert_eq!(node.supports_action(Action::Click), enabled);
            assert!(!node.supports_action(Action::Focus), "it is not carried");
            let width = TextStyle::Interface.width_of("Pointer").ceil() + 12.0 + 52.0;
            let bounds = node.bounds().expect("a box");
            assert_eq!((bounds.x0, bounds.y0, bounds.y1), (0.0, 0.0, 26.0));
            assert!((bounds.x1 - f64::from(width)).abs() <= 1.0, "{bounds:?}");
        }
    }

    /// A request another widget has captured is not answered again
    #[test]
    fn a_click_another_widget_took_does_nothing() {
        for (takes, wanted) in [
            ((|_| false) as fn(&Event) -> bool, vec![("one", true)]),
            (|event| matches!(event, Event::A11y(..)), vec![]),
        ] {
            let mut view = View::new(move || after_a_taker(takes));
            let nodes = view.nodes();
            let [node] = &nodes[..] else {
                panic!("one node, not {nodes:?}")
            };
            let id = NodeId::from(node.id().clone());
            let click = Event::A11y(
                Id::from(id.0),
                ActionRequest {
                    action: Action::Click,
                    target_tree: TreeId::ROOT,
                    target_node: id,
                    data: None,
                },
            );
            assert_eq!(view.send(&click), wanted);
        }
    }

    /// Every widget of the window hears a request, and the one it names
    /// answers. The name lasts from one view to the next
    #[test]
    fn a_click_turns_the_switch_it_names_alone() {
        let mut view = View::new(|| {
            widget::row::with_children(vec![
                named("first", false, true).into(),
                named("disabled", false, false).into(),
                named("last", true, true).into(),
            ])
            .into()
        });
        let ids = |view: &mut View| {
            (view.nodes().into_iter())
                .map(|node| NodeId::from(node.id().clone()))
                .collect::<Vec<_>>()
        };
        let before = ids(&mut view);
        assert_eq!(before.len(), 3);
        assert_eq!(ids(&mut view), before, "the same in the next view");
        for (id, wanted) in
            before
                .into_iter()
                .zip([vec![("first", true)], vec![], vec![("last", false)]])
        {
            let request = |action| {
                Event::A11y(
                    // As the toolkit names the widget of a node
                    Id::from(id.0),
                    ActionRequest {
                        action,
                        target_tree: TreeId::ROOT,
                        target_node: id,
                        data: None,
                    },
                )
            };
            assert_eq!(view.send(&request(Action::Click)), wanted);
            assert!(view.send(&request(Action::Focus)).is_empty());
        }
    }
}

// ---------------------------------------------------------------------------
// Pictures

/// Pictures for a person to look at: the kit's switch and [`reference`] in
/// each state, with a label and without, in light and dark, drawn at three
/// times their size. Each is a PPM file in the directory named by
/// `HOUSEHOLD_EVIDENCE_DIR`. It asserts nothing
#[test]
#[ignore = "writes pictures: set HOUSEHOLD_EVIDENCE_DIR"]
fn evidence() {
    const ROOM: Size = Size::new(132.0, 42.0);
    const SCALE: f32 = 3.0;
    let dir = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR");
    let dir = std::path::PathBuf::from(dir);
    let mut renderer = renderer();
    type Build = fn(bool, Option<&str>, bool) -> Element<'static, Message>;
    // The state's name, on, enabled, hovered, focused
    let states = [
        ("off", false, true, false, false),
        ("on", true, true, false, false),
        ("off-hovered", false, true, true, false),
        ("on-hovered", true, true, true, false),
        ("off-disabled", false, false, false, false),
        ("on-disabled", true, false, false, false),
        ("off-focused", false, true, false, true),
        ("on-focused", true, true, false, true),
    ];
    for (mode, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        for (whose, build) in [("kit", ours as Build), ("libcosmic", reference as Build)] {
            for label in [None, Some("Pointer")] {
                for (state, on, enabled, hovered, focused) in states {
                    if focused && whose == "libcosmic" {
                        continue;
                    }
                    let element = widget::container(build(on, label, enabled)).padding(8);
                    let mut ui =
                        UserInterface::build(element, ROOM, Cache::default(), &mut renderer);
                    if focused {
                        let mut focus = operation::focusable::focus_next::<()>();
                        ui.operate(&renderer, &mut focus);
                        if let operation::Outcome::Chain(mut next) = focus.finish() {
                            ui.operate(&renderer, next.as_mut());
                        }
                    }
                    let cursor = if hovered {
                        mouse::Cursor::Available(Point::new(20.0, 20.0))
                    } else {
                        mouse::Cursor::Unavailable
                    };
                    let text = theme.cosmic().on_bg_color().into();
                    let style = Style {
                        text_color: text,
                        icon_color: text,
                        scale_factor: f64::from(SCALE),
                    };
                    ui.draw(&mut renderer, &theme, &style, cursor);
                    let size = Size::new((ROOM.width * SCALE) as u32, (ROOM.height * SCALE) as u32);
                    let ground = theme.cosmic().bg_color().into();
                    let rgba = renderer.screenshot(size, SCALE, ground);
                    let mut ppm = format!("P6\n{} {}\n255\n", size.width, size.height).into_bytes();
                    for pixel in rgba.as_chunks::<4>().0 {
                        ppm.extend_from_slice(&pixel[..3]);
                    }
                    let worded = if label.is_some() { "label" } else { "bare" };
                    let file = dir.join(format!("{mode}_{whose}_{worded}_{state}.ppm"));
                    std::fs::write(file, ppm).expect("write the picture");
                }
            }
        }
        let grey = crate::look::disabled_text(&theme);
        println!("{mode}: the disabled text is {:?}", grey.into_rgba8());
    }
}
