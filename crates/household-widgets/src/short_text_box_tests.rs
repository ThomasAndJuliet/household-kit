// SPDX-License-Identifier: GPL-3.0-only

//! The short text box, which has what people expect of a text box, Ctrl+Z
//! among it; and the selection either box keeps while unfocused, drawn dimmed.
//!
//! The box's steps are those of [`crate::TextBox`], so the cases here
//! follow `text_box_tests.rs`'s; the widget is driven through a real
//! `UserInterface`, and what is drawn is read from iced's headless renderer.

use crate::test_renderer::renderer;
use std::sync::Arc;

use cosmic::cosmic_theme::{ThemeBuilder, palette::Srgb as Palette};
use cosmic::iced::advanced::clipboard;
use cosmic::iced::advanced::renderer::{Headless, Style};
use cosmic::iced::event::Status;
use cosmic::iced::keyboard::key::{Code, Physical};
use cosmic::iced::keyboard::{self, Key, Location, Modifiers};
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
use cosmic::iced::{Color, Event, Length, Point, Size, mouse};
use cosmic::widget::text_editor::{Cursor, Position};
use cosmic::{Element, Theme, widget};
use household_tones::{Srgb, tint};
use std::ops::Range;

use crate::Look;
use crate::Undoable;
use crate::short_text_box::Caret;
use crate::short_text_box::{Action, By, Edit, PasswordBox, Place, ShortTextBox, Since, Span};
use crate::text_box::{self, Turn};
use crate::view::{Secret, TextEntry};
use crate::{TextBox, TextMenuHistory};

fn span(anchor: usize, caret: usize) -> Span {
    Span { anchor, caret }
}

/// `text` typed into `short` a character at a time at its caret, as the
/// field reports each key
fn typed<P: Clone>(short: &mut ShortTextBox<P>, text: &str) {
    for c in text.chars() {
        let at = short.place.span.caret;
        let mut value: Vec<char> = short.value().chars().collect();
        value.insert(at, c);
        edited(
            short,
            &value.into_iter().collect::<String>(),
            span(at, at),
            span(at + 1, at + 1),
            By::Typed {
                space: c.is_whitespace(),
            },
        );
    }
}

/// The edit made `by` a key where a box stands at `place`: `with` for the characters
/// `replaced`
fn edit(place: Place, replaced: Range<usize>, with: &str, before: Span, by: By) -> Edit {
    Edit {
        replaced,
        with: with.to_string().into(),
        by,
        since: Since {
            made: place.made,
            before: vec![before],
        },
        hidden: false,
    }
}

/// An edit made `by` a key, from `before` to `after`, leaving `value`
fn edited<P: Clone>(short: &mut ShortTextBox<P>, value: &str, before: Span, after: Span, by: By) {
    let (was, is): (Vec<char>, Vec<char>) =
        (short.value().chars().collect(), value.chars().collect());
    // What is after the caret stayed, and so did what is alike before it
    let end = was.len() - (is.len() - after.caret);
    let alike = was[..end].iter().zip(&is[..after.caret]);
    let start = alike.take_while(|(was, is)| was == is).count();
    let with: String = is[start..after.caret].iter().collect();
    let edit = edit(short.place, start..end, &with, before, by);
    short.perform(Action::Edit(edit));
    assert_eq!(short.value(), value);
    assert_eq!(short.place.span, after);
}

/// Undo pressed until nothing is left: the value after each
fn undone<P: Clone>(short: &mut ShortTextBox<P>) -> Vec<String> {
    let mut values = Vec::new();
    while short.can_undo() {
        short.perform(Action::Undo);
        values.push(short.value().to_string());
    }
    values
}

#[test]
fn a_run_of_typing_is_one_step_and_a_space_after_a_word_starts_the_next() {
    let mut short: ShortTextBox = ShortTextBox::new();
    assert!(!short.can_undo() && !short.can_redo());
    typed(&mut short, "hello  world again");
    assert_eq!(undone(&mut short), ["hello  world", "hello", ""]);
    for want in ["hello", "hello  world", "hello  world again"] {
        short.perform(Action::Redo);
        assert_eq!(short.value(), want);
    }
    assert!(!short.can_redo());
}

#[test]
fn moving_the_caret_or_changing_between_typing_and_deleting_ends_a_step() {
    let mut short: ShortTextBox = ShortTextBox::new();
    typed(&mut short, "abd");
    // The caret moved left before the next key: its `before` is not where
    // the last edit left it
    edited(
        &mut short,
        "abcd",
        span(2, 2),
        span(3, 3),
        By::Typed { space: false },
    );
    edited(&mut short, "abd", span(3, 3), span(2, 2), By::Deleted);
    edited(&mut short, "ad", span(2, 2), span(1, 1), By::Deleted);
    typed(&mut short, "xy");
    assert_eq!(short.value(), "axyd");
    assert_eq!(undone(&mut short), ["ad", "abcd", "abd", ""]);
}

#[test]
fn a_paste_a_word_deleted_and_deleting_a_selection_are_a_step_each() {
    let mut short: ShortTextBox = ShortTextBox::new();
    typed(&mut short, "ab");
    edited(&mut short, "abXY", span(2, 2), span(4, 4), By::Other);
    typed(&mut short, "c");
    edited(&mut short, "abX", span(5, 3), span(3, 3), By::Deleted);
    edited(&mut short, "", span(3, 3), span(0, 0), By::Other);
    assert_eq!(undone(&mut short), ["abX", "abXYc", "abXY", "ab", ""]);
}

#[test]
fn typing_over_a_selection_is_one_step_with_the_typing_after_it() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("old");
    edited(
        &mut short,
        "n",
        span(0, 3),
        span(1, 1),
        By::Typed { space: false },
    );
    typed(&mut short, "ew");
    assert_eq!(short.value(), "new");
    assert_eq!(undone(&mut short), ["old"]);
}

#[test]
fn a_key_that_changes_nothing_is_no_step_and_joins_none() {
    let mut short: ShortTextBox = ShortTextBox::new();
    edited(&mut short, "", span(0, 0), span(0, 0), By::Deleted);
    assert!(!short.can_undo());
    typed(&mut short, "a");
    edited(&mut short, "a", span(0, 0), span(0, 0), By::Deleted);
    edited(&mut short, "", span(0, 0), span(0, 0), By::Deleted);
    assert_eq!(undone(&mut short), ["a", ""]);
}

#[test]
fn the_apps_change_is_one_step_and_where_the_field_starts_is_none() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("draft");
    assert!(!short.can_undo(), "a new box has nothing to undo");
    // Clearing a search: one step Ctrl+Z takes back
    short.replace("", Caret::End);
    assert_eq!(short.value(), "");
    assert_eq!(undone(&mut short), ["draft"]);
    // The same value again is no step
    short.replace("draft", Caret::End);
    assert!(!short.can_undo());
}

#[test]
fn undo_asks_the_field_to_put_back_the_caret_and_selection() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello world");
    edited(
        &mut short,
        "x",
        span(0, 11),
        span(1, 1),
        By::Typed { space: false },
    );
    short.perform(Action::Undo);
    assert_eq!(short.value(), "hello world");
    assert_eq!(
        short.place.span,
        span(0, 11),
        "the selection typed over is selected again"
    );
    short.perform(Action::Redo);
    assert_eq!(short.place.span, span(1, 1));
}

#[test]
fn a_step_with_the_apps_part_hands_it_back() {
    let mut short: ShortTextBox<&str> = ShortTextBox::new();
    typed(&mut short, "query");
    short.replace_with("", Caret::End, "saved search");
    assert_eq!(short.undo_part(), Some(&"saved search"));
    assert_eq!(
        short.perform(Action::Undo),
        Some(Turn::Undone("saved search"))
    );
    assert_eq!(short.value(), "query");
    assert_eq!(
        short.perform(Action::Redo),
        Some(Turn::Redone("saved search"))
    );
    short.forget_parts();
    assert!(!short.can_undo(), "the history ends at the part");
}

/// A password's box has no history to undo, and writes nothing out. A
/// plain box cannot be shown as a password, nor a password in a plain
/// field: `secure` takes only a PasswordBox, the other kinds never one
#[test]
fn a_password_keeps_no_history() {
    let mut password = PasswordBox::new();
    let whole = |value: &str| {
        Action::Edit(Edit {
            hidden: true,
            ..edit(
                PasswordBox::new().place,
                Edit::ALL,
                value,
                span(0, 0),
                By::Other,
            )
        })
    };
    password.perform(whole("hunter2"));
    password.perform(Action::Undo);
    assert_eq!(password.value(), "hunter2", "Undo does nothing");
    password.set("swordfish", Caret::End);
    assert_eq!(&*password, "swordfish");
    assert!(
        !format!("{password:?}").contains("swordfish"),
        "a password is not written out"
    );
}

/// A change leaves nothing of the password it replaces in the box's
/// buffer: the old value is zeroed where it was, the new one written over
/// the start of it (what the allocator was given back, before the buffer
/// grew, was zeroed too, but cannot be read once given back)
#[test]
fn a_passwords_change_leaves_nothing_of_the_old_one_in_its_buffer() {
    let whole = |value: &str| {
        Action::Edit(Edit {
            hidden: true,
            ..edit(
                PasswordBox::new().place,
                Edit::ALL,
                value,
                span(0, 0),
                By::Other,
            )
        })
    };
    let mut password = PasswordBox::new();
    password.perform(whole("correct horse battery staple"));
    // (shorter: written in the same buffer, which every change zeroes
    // first, so all of it can be read now)
    password.perform(whole("tr0ub4dor"));
    let buffer = password.buffer();
    assert_eq!(&buffer[..9], b"tr0ub4dor");
    assert!(
        buffer[9..].iter().all(|byte| *byte == 0),
        "the old password is left in the buffer: {buffer:?}"
    );
    // The app's change too
    password.set("x", Caret::End);
    let buffer = password.buffer();
    assert_eq!(buffer[0], b'x');
    assert!(buffer[1..].iter().all(|byte| *byte == 0));
}

/// take() hands the password over: the box is empty, still writes nothing
/// out, and can be typed into again
#[test]
fn a_password_taken_leaves_its_box_empty() {
    let mut password = PasswordBox::new();
    password.set("swordfish", Caret::End);
    assert_eq!(password.take(), "swordfish");
    assert_eq!(password.value(), "");
    assert_eq!(password.take(), "", "nothing is left to take");
    password.set("hunter2", Caret::End);
    assert_eq!(password.value(), "hunter2");
    let written = format!("{password:?}");
    assert!(!written.contains("hunter2"), "{written}");
    assert!(written.contains("(hidden)"), "{written}");
}

/// A sensitive box undoes and redoes as any box does, and writes nothing
/// of its value out: neither the box nor its field's edits
#[test]
fn a_sensitive_box_undoes_as_ever_and_writes_nothing_out() {
    let mut plain: ShortTextBox = ShortTextBox::new();
    let mut sensitive: ShortTextBox = ShortTextBox::sensitive();
    assert!(sensitive.is_sensitive() && !plain.is_sensitive());
    for short in [&mut plain, &mut sensitive] {
        typed(short, "Synthetic Person");
        short.replace("4/29", Caret::End);
    }
    assert_eq!(sensitive.value(), "4/29");
    assert_eq!(
        undone(&mut sensitive),
        undone(&mut plain),
        "the same steps back"
    );
    sensitive.perform(Action::Redo);
    plain.perform(Action::Redo);
    assert_eq!(sensitive.value(), plain.value(), "and the same forward");
    assert!(!sensitive.value().is_empty());
    let written = format!("{sensitive:?}");
    assert!(
        !written.contains("Synthetic") && written.contains("(hidden)"),
        "{written}"
    );
    // Its field's edits are not written out either; a plain box's are
    let mut window = Window::new();
    let (messages, _) = window.send(field(&sensitive), &click(IN_FIELD));
    apply(&mut sensitive, messages);
    let (messages, _) = window.send(
        field(&sensitive),
        &[press("q", Code::KeyQ, Modifiers::empty())],
    );
    let written = format!("{messages:?}");
    assert!(!written.contains("Synthetic"), "{written}");
    let edits = apply(&mut sensitive, messages);
    assert_eq!(edits.len(), 1, "the field still reports its edit");
    // and Ctrl+Z is the field's, published for the box to undo
    let (messages, _) = window.send(
        field(&sensitive),
        &[press("z", Code::KeyZ, Modifiers::CTRL)],
    );
    assert_eq!(messages, [Message::Box(Action::Undo)]);
}

fn shown_password(password: &PasswordBox) -> TextEntry<'_, Message, Secret> {
    TextEntry::secret(password, Message::Box).shown(true)
}

/// A password shown as a plain field is drawn as a text box is, the same
/// size, and keeps a password's ways: Ctrl+Z taken and nothing undone,
/// its edits not written out
#[test]
fn a_password_shown_plain_is_a_text_fields_size_and_a_passwords_box() {
    let mut window = Window::new();
    let mut password = PasswordBox::new();
    password.set("generated-secret", Caret::End);
    let plain: ShortTextBox = ShortTextBox::starting_with("generated-secret");
    assert_eq!(
        window.size_of(shown_password(&password)),
        window.size_of(field(&plain)),
        "the size a text box is"
    );
    let (messages, _) = window.send(shown_password(&password), &click(IN_FIELD));
    for message in messages {
        if let Message::Box(action) = message {
            password.perform(action);
        }
    }
    let (messages, _) = window.send(
        shown_password(&password),
        &[press("q", Code::KeyQ, Modifiers::empty())],
    );
    assert!(
        !format!("{messages:?}").contains("generated-secret"),
        "{messages:?}"
    );
    for message in messages {
        if let Message::Box(action) = message {
            password.perform(action);
        }
    }
    let (messages, statuses) = window.send(
        shown_password(&password),
        &[press("z", Code::KeyZ, Modifiers::CTRL)],
    );
    assert!(messages.is_empty(), "no history to undo: {messages:?}");
    assert_eq!(statuses, [Status::Captured]);
}

/// Keys as a window can give them, many at once before the app answers
/// (typing fast, a VNC session): the input edits its own copy of the value
/// with each, so a character the field does not take must be refused as it
/// comes, not by the app afterwards
#[test]
fn a_field_refuses_what_it_does_not_take_however_fast_it_comes() {
    fn pick(short: &ShortTextBox, accepting: bool) -> TextEntry<'_, Message> {
        match accepting {
            true => field(short).accepts(|c| !c.is_whitespace()),
            false => field(short),
        }
    }
    let keys: Vec<(Event, Point)> = "alpha beta"
        .chars()
        .map(|c| {
            let letter = c.to_string();
            key(
                Key::Character(letter.clone().into()),
                Code::KeyA,
                Modifiers::empty(),
                Some(&letter),
            )
        })
        .collect();
    for (accepting, want) in [(true, "alphabeta"), (false, "alpha beta")] {
        let mut window = Window::new();
        let mut short: ShortTextBox = ShortTextBox::new();
        let (messages, _) = window.send(pick(&short, accepting), &click(IN_FIELD));
        apply(&mut short, messages);
        // All ten keys at once, before the app has answered any
        let (messages, statuses) = window.send(pick(&short, accepting), &keys);
        apply(&mut short, messages);
        assert_eq!(short.value(), want, "taking only some: {accepting}");
        assert_eq!(statuses.len(), 10);
    }
}

#[test]
fn the_menu_offers_a_short_boxs_undo_and_redo() {
    let mut short: ShortTextBox = ShortTextBox::new();
    let history = TextMenuHistory::of(&short, |action| action);
    assert!(!history.can_undo && !history.can_redo);
    assert_eq!((history.undo, history.redo), (Action::Undo, Action::Redo));
    typed(&mut short, "a");
    assert!(TextMenuHistory::of(&short, |action| action).can_undo);
}

// ---------------------------------------------------------------------------
// The widget
// ---------------------------------------------------------------------------

const WINDOW: Size = Size::new(320.0, 120.0);
/// Inside the field, at the window's top, and below it
const IN_FIELD: Point = Point::new(150.0, 16.0);
const BELOW: Point = Point::new(150.0, 100.0);

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Box(Action),
    Submit,
}

/// A clipboard holding `0`
#[derive(Default)]
struct Board(Option<String>);

impl clipboard::Clipboard for Board {
    fn read(&self, _: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _: clipboard::Kind, text: String) {
        self.0 = Some(text);
    }
}

/// A window kept between builds, as the event loop keeps it
struct Window {
    renderer: cosmic::Renderer,
    cache: Cache,
    board: Board,
}

impl Window {
    fn new() -> Self {
        let renderer = renderer();
        Self {
            renderer,
            cache: Cache::default(),
            board: Board::default(),
        }
    }

    /// `view` built, given each event with the pointer where it says; what
    /// was published and whether each event was captured
    fn send<'a, M: 'a>(
        &mut self,
        view: impl Into<Element<'a, M>>,
        events: &[(Event, Point)],
    ) -> (Vec<M>, Vec<Status>) {
        let element = page(view.into());
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(element, WINDOW, cache, &mut self.renderer);
        let mut messages = Vec::new();
        let mut statuses = Vec::new();
        for (event, at) in events {
            let (_, status) = ui.update(
                std::slice::from_ref(event),
                mouse::Cursor::Available(*at),
                &mut self.renderer,
                &mut self.board,
                &mut messages,
            );
            statuses.extend(status);
        }
        self.cache = ui.into_cache();
        (messages, statuses)
    }

    /// The size `view`'s text field is laid out at
    fn size_of<'a, M: 'a>(&mut self, view: impl Into<Element<'a, M>>) -> Size {
        use cosmic::iced::advanced::widget::{Id, Operation, operation};
        struct Find(Option<Size>);
        impl Operation for Find {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn text_input(
                &mut self,
                _: Option<&Id>,
                bounds: cosmic::iced::Rectangle,
                _: &mut dyn operation::TextInput,
            ) {
                self.0.get_or_insert(bounds.size());
            }
        }
        let mut ui = UserInterface::build(
            page(view.into()),
            WINDOW,
            Cache::default(),
            &mut self.renderer,
        );
        let mut find = Find(None);
        ui.operate(&self.renderer, &mut find);
        find.0.expect("a text field")
    }

    /// `view` drawn in `theme`, the pointer away from it
    fn shot<'a, M: 'a>(&mut self, view: impl Into<Element<'a, M>>, theme: &Theme) -> Shot {
        self.shot_at(view, theme, BELOW)
    }

    /// `view` drawn in `theme`, the pointer at `pointer`
    fn shot_at<'a, M: 'a>(
        &mut self,
        view: impl Into<Element<'a, M>>,
        theme: &Theme,
        pointer: Point,
    ) -> Shot {
        let element = page(view.into());
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(element, WINDOW, cache, &mut self.renderer);
        // The pointer there, and the frame asked for, as the event loop
        // does before drawing: an editor takes its state's look from it
        let redraw = Event::Window(cosmic::iced::window::Event::RedrawRequested(
            std::time::Instant::now(),
        ));
        let _ = ui.update(
            &[
                Event::Mouse(mouse::Event::CursorMoved { position: pointer }),
                redraw,
            ],
            mouse::Cursor::Available(pointer),
            &mut self.renderer,
            &mut self.board,
            &mut Vec::new(),
        );
        let style = Style {
            text_color: theme.cosmic().on_bg_color().into(),
            ..Style::default()
        };
        ui.draw(
            &mut self.renderer,
            theme,
            &style,
            mouse::Cursor::Available(pointer),
        );
        self.cache = ui.into_cache();
        Shot(self.renderer.screenshot(
            cosmic::iced::Size::new(WINDOW.width as u32, WINDOW.height as u32),
            1.0,
            Color::BLACK,
        ))
    }
}

/// `content` at the top of a window with the theme's background
fn page<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    widget::container(widget::column::with_children(vec![content]))
        .class(cosmic::theme::Container::Background)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct Shot(Vec<u8>);

impl Shot {
    fn at(&self, at: Point) -> [u8; 3] {
        let i = (at.y as usize * WINDOW.width as usize + at.x as usize) * 4;
        [self.0[i], self.0[i + 1], self.0[i + 2]]
    }

    /// How many pixels of the box's row (its top 32) are within 3 of `colour`
    fn count(&self, colour: [u8; 3]) -> usize {
        self.count_in(0..32, colour)
    }

    /// How many pixels of `rows` are within 3 of `colour`
    fn count_in(&self, rows: std::ops::Range<usize>, colour: [u8; 3]) -> usize {
        rows.flat_map(|y| (0..WINDOW.width as usize).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let pixel = self.at(Point::new(x as f32, y as f32));
                (0..3).all(|i| pixel[i].abs_diff(colour[i]) <= 3)
            })
            .count()
    }
}

fn click(at: Point) -> Vec<(Event, Point)> {
    vec![
        (Event::Mouse(mouse::Event::CursorMoved { position: at }), at),
        (
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            at,
        ),
        (
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            at,
        ),
    ]
}

fn key(key: Key, code: Code, modifiers: Modifiers, text: Option<&str>) -> (Event, Point) {
    (
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: text.map(Into::into),
            repeat: false,
        }),
        IN_FIELD,
    )
}

/// A letter pressed: with Ctrl, a shortcut, with no text
fn press(letter: &str, code: Code, modifiers: Modifiers) -> (Event, Point) {
    let text = (!modifiers.control()).then_some(letter);
    key(Key::Character(letter.into()), code, modifiers, text)
}

fn named(named: keyboard::key::Named, code: Code) -> (Event, Point) {
    key(Key::Named(named), code, Modifiers::empty(), None)
}

fn modifiers(held: Modifiers) -> (Event, Point) {
    (
        Event::Keyboard(keyboard::Event::ModifiersChanged(held)),
        IN_FIELD,
    )
}

fn field(short: &ShortTextBox) -> TextEntry<'_, Message> {
    TextEntry::new(short, Message::Box).on_submit(Message::Submit)
}

/// The box's actions among `messages`, done to it; its edits
fn apply(short: &mut ShortTextBox, messages: Vec<Message>) -> Vec<Edit> {
    let mut edits = Vec::new();
    for message in messages {
        if let Message::Box(action) = message {
            if let Action::Edit(edit) = &action {
                edits.push(edit.clone());
            }
            short.perform(action);
        }
    }
    edits
}

#[test]
fn ctrl_z_is_the_fields_only_while_it_is_focused() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello");
    let ctrl_z = press("z", Code::KeyZ, Modifiers::CTRL);
    // Unfocused, the key goes on to the app (Marginalium's notes Undo)
    let (messages, statuses) = window.send(field(&short), std::slice::from_ref(&ctrl_z));
    assert!(messages.is_empty());
    assert_eq!(statuses, [Status::Ignored]);
    // Focused, it is the field's, and taken
    let (messages, _) = window.send(field(&short), &click(IN_FIELD));
    apply(&mut short, messages);
    let (messages, _) = window.send(field(&short), &[press("s", Code::KeyS, Modifiers::empty())]);
    apply(&mut short, messages);
    assert_eq!(short.value(), "hellos");
    for (keys, want) in [
        (ctrl_z.clone(), Action::Undo),
        (
            press("z", Code::KeyZ, Modifiers::CTRL | Modifiers::SHIFT),
            Action::Redo,
        ),
        (press("y", Code::KeyY, Modifiers::CTRL), Action::Redo),
    ] {
        let (messages, statuses) = window.send(field(&short), &[keys]);
        assert_eq!(messages, [Message::Box(want)]);
        assert_eq!(statuses, [Status::Captured]);
    }
}

#[test]
fn a_password_field_takes_ctrl_z_and_does_nothing() {
    let mut window = Window::new();
    let short = PasswordBox::new();
    window.send(secret(&short), &click(IN_FIELD));
    let (messages, statuses) =
        window.send(secret(&short), &[press("z", Code::KeyZ, Modifiers::CTRL)]);
    assert!(messages.is_empty(), "{messages:?}");
    assert_eq!(statuses, [Status::Captured]);
    let (messages, _) = window.send(
        secret(&short),
        &[press("a", Code::KeyA, Modifiers::empty())],
    );
    assert!(
        matches!(&messages[..], [Message::Box(Action::Edit(edit))] if edit.hidden),
        "what is typed is not to be kept: {messages:?}"
    );
}

#[test]
fn the_field_says_what_was_typed_and_where_and_enter_submits() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::new();
    let (messages, _) = window.send(field(&short), &click(IN_FIELD));
    apply(&mut short, messages);
    let (messages, _) = window.send(field(&short), &[press("a", Code::KeyA, Modifiers::empty())]);
    let on = short.place;
    let edits = apply(&mut short, messages);
    assert_eq!(
        edits,
        [edit(on, 0..0, "a", span(0, 0), By::Typed { space: false })]
    );
    let (messages, _) = window.send(
        field(&short),
        &[named(keyboard::key::Named::Backspace, Code::Backspace)],
    );
    let edits = apply(&mut short, messages);
    assert_eq!(
        edits.iter().map(|edit| edit.by).collect::<Vec<_>>(),
        [By::Deleted]
    );
    let (messages, _) = window.send(
        field(&short),
        &[named(keyboard::key::Named::Enter, Code::Enter)],
    );
    assert_eq!(messages, [Message::Submit]);
    assert_eq!(short.value(), "", "no new line");
}

#[test]
fn undo_puts_the_selection_back_in_the_field() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello world");
    let (messages, _) = window.send(field(&short), &click(IN_FIELD));
    apply(&mut short, messages);
    let (messages, _) = window.send(field(&short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    apply(&mut short, messages);
    let (messages, _) = window.send(field(&short), &[press("x", Code::KeyX, Modifiers::empty())]);
    apply(&mut short, messages);
    assert_eq!(short.value(), "x");
    short.perform(Action::Undo);
    assert_eq!(short.value(), "hello world");
    // The field, built again, has the selection back: what is typed next
    // replaces it
    let (messages, _) = window.send(field(&short), &[press("y", Code::KeyY, Modifiers::empty())]);
    let edits = apply(&mut short, messages);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(edits[0].since.before[0], span(0, 11));
    assert_eq!(short.value(), "y");
}

#[test]
fn shift_click_extends_the_selection_from_where_it_was() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello world");
    // The caret at the end, by a click past the text
    let (messages, _) = window.send(field(&short), &click(Point::new(300.0, 16.0)));
    apply(&mut short, messages);
    let mut events = vec![modifiers(Modifiers::SHIFT)];
    events.extend(click(Point::new(1.0, 16.0)));
    events.push(modifiers(Modifiers::empty()));
    let (messages, _) = window.send(field(&short), &events);
    apply(&mut short, messages);
    let (messages, _) = window.send(field(&short), &[press("x", Code::KeyX, Modifiers::empty())]);
    let edits = apply(&mut short, messages);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(
        edits[0].since.before[0],
        span(11, 0),
        "selected from the caret to the click"
    );
    assert_eq!(short.value(), "x");
}

// Two clicks soon after each other select a word, but with Shift they go on extending: from
// where the selection began to the far end of the word.
#[test]
fn shift_click_twice_extends_the_selection_too() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello world");
    window.send(field(&short), &click(Point::new(300.0, 16.0)));
    let mut events = vec![modifiers(Modifiers::SHIFT)];
    events.extend(click(Point::new(20.0, 16.0)));
    events.extend(click(Point::new(20.0, 16.0)));
    events.push(modifiers(Modifiers::empty()));
    window.send(field(&short), &events);
    let (messages, _) = window.send(field(&short), &[press("x", Code::KeyX, Modifiers::empty())]);
    let edits = apply(&mut short, messages);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(edits[0].since.before[0], span(11, 0));
}

// ---------------------------------------------------------------------------
// A selection kept while unfocused, drawn dimmed
// ---------------------------------------------------------------------------

/// The light theme with the accent the household's references use
fn theme() -> Theme {
    let accent = Palette::new(f32::from(0x7f_u8) / 255.0, f32::from(0x24_u8) / 255.0, 0.0);
    Theme::custom(Arc::new(ThemeBuilder::light().accent(accent).build()))
}

fn rgb8(c: Color) -> [u8; 3] {
    let [r, g, b, _] = c.into_rgba8();
    [r, g, b]
}

/// The accent, and the household's selection tint of it over `beneath`
fn accent_and_tint(theme: &Theme, beneath: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    let accent = rgb8(theme.cosmic().accent_color().into());
    let [r, g, b] = accent;
    let [br, bg, bb] = beneath;
    let tinted = tint(Srgb::from_rgb8(r, g, b), Srgb::from_rgb8(br, bg, bb));
    (accent, tinted.to_rgb8())
}

/// A field with "hello world" all selected, drawn after `then`
fn selected_field(then: &[(Event, Point)], theme: &Theme) -> Shot {
    let mut window = Window::new();
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    window.send(field(&short), &click(IN_FIELD));
    window.send(field(&short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    window.send(field(&short), then);
    window.shot(field(&short), theme)
}

#[test]
fn a_fields_selection_kept_unfocused_is_drawn_in_the_tint() {
    let theme = theme();
    // Focused: the solid accent
    let focused = selected_field(&[], &theme);
    // Past the text, the field's own background
    let beneath = focused.at(Point::new(300.0, 16.0));
    let (accent, tinted) = accent_and_tint(&theme, beneath);
    assert!(focused.count(accent) > 100, "a focused selection is solid");
    assert!(focused.count(tinted) < 10);
    // A press elsewhere (a menu opened) takes the focus, not the selection
    let kept = selected_field(&click(BELOW), &theme);
    assert!(
        kept.count(tinted) > 100,
        "the selection kept is drawn in the tint: {} pixels",
        kept.count(tinted)
    );
    assert!(kept.count(accent) < 10, "and not as a focused one");
    // Esc lets the selection go, as libcosmic does: nothing is drawn
    let gone = selected_field(&[named(keyboard::key::Named::Escape, Code::Escape)], &theme);
    assert!(gone.count(tinted) < 10 && gone.count(accent) < 10);
}

#[test]
fn a_text_boxs_selection_kept_unfocused_is_drawn_in_the_tint() {
    let theme = theme();
    let selected: TextBox = TextBox::starting_with(
        "hello world",
        text_box::Caret::At(Cursor {
            position: Position {
                line: 0,
                column: 11,
            },
            selection: Some(Position { line: 0, column: 0 }),
        }),
    );
    fn view(text_box: &TextBox) -> Element<'_, text_box::Action> {
        text_box::wrap(
            text_box::editor(text_box, Look::normal(), |action| action).height(32.0),
            text_box,
            |action| action,
        )
    }
    // Never focused (the app selected in it): nothing is kept, so nothing
    // drawn
    let mut window = Window::new();
    let never = window.shot(view(&selected), &theme);
    let beneath = never.at(Point::new(300.0, 16.0));
    let (accent, tinted) = accent_and_tint(&theme, beneath);
    assert!(never.count(tinted) < 10 && never.count(accent) < 10);
    // Focused (the click's own action not done, so the selection stays):
    // the solid accent
    window.send(view(&selected), &click(IN_FIELD));
    let focused = window.shot(view(&selected), &theme);
    assert!(focused.count(accent) > 100, "a focused selection is solid");
    assert!(focused.count(tinted) < 10);
    // A press elsewhere (a menu opened) takes the focus, not the selection
    window.send(view(&selected), &click(BELOW));
    let kept = window.shot(view(&selected), &theme);
    assert!(
        kept.count(tinted) > 100,
        "the selection kept is drawn in the tint: {} pixels",
        kept.count(tinted)
    );
    assert!(kept.count(accent) < 10);
    // Without a selection, nothing
    let none: TextBox = TextBox::starting_with("hello world", text_box::Caret::End);
    let mut window = Window::new();
    let plain = window.shot(view(&none), &theme);
    assert!(plain.count(tinted) < 10 && plain.count(accent) < 10);
}

#[test]
fn the_apps_same_value_again_moves_nothing() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("term");
    edited(
        &mut short,
        "terms",
        span(4, 4),
        span(5, 5),
        By::Typed { space: false },
    );
    let before = short.place;
    // A reload putting the same term back: no step, and the caret left
    short.replace("terms", Caret::End);
    let after = short.place;
    assert_eq!((after.made, after.span), (before.made, before.span));
    assert_eq!(undone(&mut short), ["term"]);
}

#[test]
fn the_app_puts_the_caret_and_selection_by_graphemes() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("");
    short.replace(
        "naïve café",
        Caret::At {
            anchor: 6,
            caret: 10,
        },
    );
    assert_eq!(short.place.span, span(6, 10));
    short.replace(
        "abc",
        Caret::At {
            anchor: 1,
            caret: 99,
        },
    );
    assert_eq!(short.place.span, span(1, 3), "kept inside the value");
}

#[test]
fn a_passwords_edit_is_not_written_out() {
    let edit = Edit {
        hidden: true,
        ..edit(
            PasswordBox::new().place,
            3..14,
            "hunter2",
            span(3, 14),
            By::Other,
        )
    };
    let written = format!("{edit:?}");
    assert!(!written.contains("hunter2"), "{written}");
    // Nor how long it is, which where the caret was would tell
    assert!(!written.contains(|c: char| c.is_ascii_digit()), "{written}");
}

#[test]
fn what_an_input_method_commits_is_typing_and_a_paste_is_a_step_of_its_own() {
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::new();
    let (messages, _) = window.send(field(&short), &click(IN_FIELD));
    apply(&mut short, messages);
    let commit = Event::InputMethod(cosmic::iced::advanced::input_method::Event::Commit(
        "日本".into(),
    ));
    let (messages, _) = window.send(field(&short), &[(commit, IN_FIELD)]);
    let edits = apply(&mut short, messages);
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(edits[0].by, By::Typed { space: false });
    let (messages, _) = window.send(field(&short), &[press("x", Code::KeyX, Modifiers::empty())]);
    apply(&mut short, messages);
    assert_eq!(short.value(), "日本x");
    assert_eq!(undone(&mut short), [""], "one run of typing");
    window.board = Board(Some("pasted".into()));
    let (messages, _) = window.send(field(&short), &[press("v", Code::KeyV, Modifiers::CTRL)]);
    assert!(
        matches!(&messages[..], [Message::Box(Action::Edit(edit))]
            if edit.with.as_str() == "pasted" && edit.by == By::Other),
        "{messages:?}"
    );
}

/// A field never focused keeps nothing: the app's selection in it is not
/// drawn as a kept one
#[test]
fn a_field_never_focused_draws_no_kept_selection() {
    let theme = theme();
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("");
    window.send(field(&short), &[]);
    short.replace(
        "hello world",
        Caret::At {
            anchor: 0,
            caret: 11,
        },
    );
    window.send(field(&short), &[]);
    let shot = window.shot(field(&short), &theme);
    let (accent, tinted) = accent_and_tint(&theme, shot.at(Point::new(300.0, 16.0)));
    assert!(shot.count(tinted) < 10 && shot.count(accent) < 10);
}

/// The field's own menu: while it is open the field keeps the keyboard and
/// its selection is solid; a press elsewhere then keeps it, in the tint
#[test]
fn a_selection_is_kept_through_the_fields_menu() {
    let theme = theme();
    let mut window = Window::new();
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    fn view(short: &ShortTextBox) -> Element<'_, Message> {
        field(short).into()
    }
    window.send(view(&short), &click(IN_FIELD));
    window.send(view(&short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    let right = [
        (
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
            IN_FIELD,
        ),
        (
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
            IN_FIELD,
        ),
    ];
    window.send(view(&short), &right);
    let open = window.shot(view(&short), &theme);
    let (accent, tinted) = accent_and_tint(&theme, open.at(Point::new(300.0, 16.0)));
    assert!(
        open.count(accent) > 100,
        "the menu open, the selection is solid"
    );
    window.send(view(&short), &click(Point::new(315.0, 115.0)));
    let kept = window.shot(view(&short), &theme);
    assert!(
        kept.count(tinted) > 100,
        "kept after the menu: {} pixels",
        kept.count(tinted)
    );
}

/// Two fields: the one left keeps its selection, in the tint, while the
/// other has the keyboard and what is typed goes to it alone
#[test]
fn of_two_fields_the_one_left_keeps_its_selection() {
    let theme = theme();
    let mut window = Window::new();
    let (mut first, mut second): (ShortTextBox, ShortTextBox) = (
        ShortTextBox::starting_with("hello world"),
        ShortTextBox::starting_with("other"),
    );
    #[derive(Clone, Debug)]
    enum Two {
        First(Action),
        Second(Action),
    }
    fn view<'a>(first: &'a ShortTextBox, second: &'a ShortTextBox) -> Element<'a, Two> {
        widget::column::with_children(vec![
            TextEntry::new(first, Two::First).into(),
            TextEntry::new(second, Two::Second).into(),
        ])
        .into()
    }
    fn apply(first: &mut ShortTextBox, second: &mut ShortTextBox, messages: Vec<Two>) {
        for message in messages {
            match message {
                Two::First(action) => first.perform(action),
                Two::Second(action) => second.perform(action),
            };
        }
    }
    let (messages, _) = window.send(view(&first, &second), &click(IN_FIELD));
    apply(&mut first, &mut second, messages);
    let (messages, _) = window.send(
        view(&first, &second),
        &[press("a", Code::KeyA, Modifiers::CTRL)],
    );
    apply(&mut first, &mut second, messages);
    let in_second = Point::new(150.0, 52.0);
    let (messages, _) = window.send(view(&first, &second), &click(in_second));
    apply(&mut first, &mut second, messages);
    let mut typed = press("s", Code::KeyS, Modifiers::empty());
    typed.1 = in_second;
    let (messages, _) = window.send(view(&first, &second), &[typed]);
    apply(&mut first, &mut second, messages);
    assert_eq!((first.value(), &second[..5]), ("hello world", "other"));
    assert_eq!(second.len(), 6, "the typing went to the second");
    let shot = window.shot(view(&first, &second), &theme);
    let (accent, tinted) = accent_and_tint(&theme, shot.at(Point::new(300.0, 16.0)));
    assert!(
        shot.count_in(0..32, tinted) > 100,
        "the first keeps its selection: {} pixels",
        shot.count_in(0..32, tinted)
    );
    assert!(shot.count_in(0..32, accent) < 10);
}

/// The app setting the value while a selection is kept: the selection drawn
/// would be of the old value, so it goes
#[test]
fn the_apps_new_value_lets_a_kept_selection_go() {
    let theme = theme();
    let mut window = Window::new();
    let mut short: ShortTextBox = ShortTextBox::starting_with("hello world");
    window.send(field(&short), &click(IN_FIELD));
    window.send(field(&short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    window.send(field(&short), &click(BELOW));
    let kept = window.shot(field(&short), &theme);
    let (_, tinted) = accent_and_tint(&theme, kept.at(Point::new(300.0, 16.0)));
    assert!(kept.count(tinted) > 100);
    short.replace("something else", Caret::End);
    window.send(field(&short), &[]);
    let after = window.shot(field(&short), &theme);
    assert!(after.count(tinted) < 10, "{} pixels", after.count(tinted));
}

// ---------------------------------------------------------------------------
// The look: two kinds of text box (rule 25a, 8 Nov)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Kind {
    Prominent,
    NormalEditor,
    NormalField,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    Rest,
    Hovered,
    Focused,
    Behind,
    Kept,
}

fn editor_view(text_box: &TextBox, look: Look) -> Element<'_, Message> {
    text_box::wrap(
        text_box::editor(text_box, look, |_| Message::Submit).height(40.0),
        text_box,
        |_| Message::Submit,
    )
}

/// `kind` in the state `is`, drawn in `theme`
fn looked(kind: Kind, is: Is, theme: &Theme) -> Shot {
    let mut window = Window::new();
    let selected: TextBox = TextBox::starting_with(
        "hello world",
        text_box::Caret::At(Cursor {
            position: Position {
                line: 0,
                column: 11,
            },
            selection: Some(Position { line: 0, column: 0 }),
        }),
    );
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    let behind = is == Is::Behind;
    let view = || -> Element<'_, Message> {
        match kind {
            Kind::Prominent => editor_view(&selected, Look::prominent().behind(behind)),
            Kind::NormalEditor => editor_view(&selected, Look::normal().behind(behind)),
            Kind::NormalField => field(&short).into(),
        }
    };
    let mut events = Vec::new();
    if matches!(is, Is::Focused | Is::Behind | Is::Kept) {
        events.extend(click(IN_FIELD));
    }
    if behind {
        events.push(window_event(cosmic::iced::window::Event::Unfocused));
    }
    if is == Is::Kept {
        events.push(press("a", Code::KeyA, Modifiers::CTRL));
        events.extend(click(BELOW));
    }
    window.send(view(), &events);
    let pointer = if is == Is::Hovered { IN_FIELD } else { BELOW };
    window.shot_at(view(), theme, pointer)
}

fn hex(colour: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

/// Each kind in each state, on COSMIC's own dark and light themes, against
/// the values chosen on 8 Nov. The normal box's focused border is the muted
/// accent, on which the rule settled later
#[test]
fn each_kind_of_text_box_in_each_state_is_drawn_as_the_rule_says() {
    let mut wrong = Vec::new();
    for (theme, page, accent, rest, hovered, faded) in [
        (
            Theme::dark(),
            "#1b1b1b",
            "#63d0df",
            "#5c5c5c",
            "#8d8d8d",
            "#60969e",
        ),
        (
            Theme::light(),
            "#ebebeb",
            "#00525a",
            "#b0b0b0",
            "#787878",
            "#588185",
        ),
    ] {
        let dark = theme.cosmic().is_dark;
        assert_eq!(hex(rgb8(theme.cosmic().accent_color().into())), accent);
        let muted =
            household_tones::muted_accent(Srgb::parse(accent).expect("a colour"), dark).to_hex();
        for kind in [Kind::Prominent, Kind::NormalEditor, Kind::NormalField] {
            for is in [Is::Rest, Is::Hovered, Is::Focused, Is::Behind, Is::Kept] {
                let want = match (kind, is) {
                    (Kind::Prominent, Is::Focused) => accent.to_string(),
                    (Kind::Prominent, Is::Behind) => faded.to_string(),
                    (Kind::Prominent, _) => rest.to_string(),
                    (_, Is::Hovered) => hovered.to_string(),
                    (_, Is::Focused) => muted.clone(),
                    (_, Is::Rest | Is::Behind | Is::Kept) => rest.to_string(),
                };
                let shot = looked(kind, is, &theme);
                // The border's outermost pixel, half way down the box
                let edge = hex(shot.at(Point::new(0.0, 16.0)));
                let ground = hex(shot.at(Point::new(300.0, 16.0)));
                if edge != want || ground != page {
                    wrong.push(format!(
                        "{} {kind:?} {is:?}: border {edge}, want {want}; ground {ground}, want {page}",
                        if dark { "dark" } else { "light" }
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The width of each kind's border: 4 px prominent, 1 px normal at rest and
/// 2 px focused
#[test]
fn each_kind_of_text_box_has_its_border_width() {
    let theme = Theme::dark();
    let page = [0x1b, 0x1b, 0x1b];
    let width = |shot: &Shot| {
        (0..8)
            .take_while(|x| shot.at(Point::new(*x as f32, 16.0)) != page)
            .count()
    };
    assert_eq!(width(&looked(Kind::Prominent, Is::Rest, &theme)), 4);
    assert_eq!(width(&looked(Kind::Prominent, Is::Focused, &theme)), 4);
    assert_eq!(width(&looked(Kind::NormalField, Is::Rest, &theme)), 1);
    assert_eq!(width(&looked(Kind::NormalField, Is::Focused, &theme)), 2);
    assert_eq!(width(&looked(Kind::NormalEditor, Is::Focused, &theme)), 2);
}

/// A prominent box in a window behind others fades its own window's accent,
/// not the accent of the theme it is drawn in (the window in front's)
#[test]
fn a_prominent_box_behind_fades_its_own_windows_accent() {
    let theme = Theme::dark();
    let own = Color::from_rgb8(0xd0, 0x63, 0x63);
    let look = Look::prominent().behind(true).accent(own);
    let border = look.border(&theme, crate::look::State::Focused).color;
    let page = household_tones::Srgb::hex(0x1b1b1b);
    let rgba = |c: Color| household_tones::Srgba::new(c.r, c.g, c.b, c.a);
    let rest = household_tones::DARK_REST_BORDER.with_alpha(1.0);
    let want = household_tones::faded_accent(rgba(own), rest, page);
    assert_eq!(hex(rgb8(border)), want.to_hex());
    let front = Look::prominent().accent(own);
    assert_eq!(
        hex(rgb8(
            front.border(&theme, crate::look::State::Focused).color
        )),
        "#d06363",
        "in front, its own accent"
    );
}

/// Every step a field's edit starts can carry the app's part (a search
/// field's match), handed back by its Undo and Redo; typing that joins a
/// step keeps the part the step began with
#[test]
fn a_fields_own_steps_carry_the_apps_part() {
    let mut short: ShortTextBox<usize> = ShortTextBox::starting_with("rule");
    let typing = By::Typed { space: false };
    // Select all and type over it, the reader at match 2: one step
    short.perform_with(
        Action::Edit(edit(short.place, 0..4, "x", span(0, 4), typing)),
        2,
    );
    short.perform_with(
        Action::Edit(edit(short.place, 1..1, "y", span(1, 1), typing)),
        0,
    );
    assert_eq!(short.undo_part(), Some(&2), "the part the step began with");
    assert_eq!(short.perform(Action::Undo), Some(Turn::Undone(2)));
    assert_eq!(short.value(), "rule");
    assert_eq!(short.perform(Action::Redo), Some(Turn::Redone(2)));
}

/// Esc closing a field's menu is the menu's: the field keeps its selection,
/// and a press elsewhere then keeps it too, drawn in the tint
#[test]
fn esc_closing_a_fields_menu_keeps_its_selection() {
    let theme = theme();
    let mut window = Window::new();
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    fn view(short: &ShortTextBox) -> Element<'_, Message> {
        field(short).into()
    }
    window.send(view(&short), &click(IN_FIELD));
    window.send(view(&short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    window.send(
        view(&short),
        &[
            (
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
                IN_FIELD,
            ),
            (
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
                IN_FIELD,
            ),
        ],
    );
    let (_, statuses) = window.send(
        view(&short),
        &[named(keyboard::key::Named::Escape, Code::Escape)],
    );
    assert_eq!(statuses, [Status::Captured], "the menu's Esc");
    window.send(view(&short), &click(Point::new(315.0, 115.0)));
    let kept = window.shot(view(&short), &theme);
    let (_, tinted) = accent_and_tint(&theme, kept.at(Point::new(300.0, 16.0)));
    assert!(
        kept.count(tinted) > 100,
        "kept after Esc: {} pixels",
        kept.count(tinted)
    );
}

/// A short text box's words are the module's, and a plain one is a control
/// high: the Interface line and the control's room about it, at every
/// interface size (32, 34, 36), as a password shown plain is
#[test]
fn a_plain_field_is_a_control_high() {
    let mut window = Window::new();
    let short: ShortTextBox = ShortTextBox::starting_with("words");
    let password = PasswordBox::new();
    use crate::view::InterfaceSize;
    for (size, control) in [
        (InterfaceSize::Fourteen, 32.0),
        (InterfaceSize::Sixteen, 34.0),
        (InterfaceSize::Eighteen, 36.0),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        assert_eq!(crate::spacing::control_height(), control);
        assert_eq!(window.size_of(field(&short)).height, control, "{size:?}");
        assert_eq!(
            window.size_of(shown_password(&password)).height,
            control,
            "{size:?}"
        );
    }
}

/// The toolkit places the caret and the selection from a paragraph it keeps
/// in the input's state, shaped when the words last changed. A box kept
/// through a change of the interface size is told its paragraph is stale,
/// so a selection made at 14 covers the words as they are drawn at 18:
/// as wide as one made in a box that was built at 18
#[test]
fn a_selection_kept_through_a_change_of_size_covers_the_words_as_drawn() {
    use crate::view::InterfaceSize;
    let theme = theme();
    let accent = rgb8(theme.cosmic().accent_color().into());
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    let select = [press("a", Code::KeyA, Modifiers::CTRL)];
    // How much of the box is the selection: the accent in its rows (36 at
    // the largest size), the letters drawn over it left out
    let width = |shot: &Shot| shot.count_in(0..36, accent);

    let mut kept = Window::new();
    let at_fourteen = {
        let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
        kept.send(field(&short), &click(IN_FIELD));
        kept.send(field(&short), &select);
        width(&kept.shot(field(&short), &theme))
    };
    let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let through = width(&kept.shot(field(&short), &theme));

    let mut fresh = Window::new();
    fresh.send(field(&short), &click(IN_FIELD));
    fresh.send(field(&short), &select);
    let built = width(&fresh.shot(field(&short), &theme));

    assert!(at_fourteen > 400, "a selection is drawn: {at_fourteen}");
    assert!(built > at_fourteen, "the words are wider at 18");
    assert_eq!(
        through, built,
        "the selection kept from 14 ({at_fourteen} pixels there) covers the words at 18"
    );
}

/// The same of a selection kept unfocused, which is drawn from the field's
/// own copy of the input's state: it too covers the words as drawn
#[test]
fn an_unfocused_selection_kept_through_a_change_of_size_covers_the_words() {
    use crate::view::InterfaceSize;
    let theme = theme();
    let short: ShortTextBox = ShortTextBox::starting_with("hello world");
    let select = [press("a", Code::KeyA, Modifiers::CTRL)];
    // The selection's tint over the box's own background, in the box's rows
    let tinted = |shot: &Shot| {
        let beneath = shot.at(Point::new(300.0, 16.0));
        shot.count_in(0..36, accent_and_tint(&theme, beneath).1)
    };

    let mut kept = Window::new();
    let at_fourteen = {
        let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
        kept.send(field(&short), &click(IN_FIELD));
        kept.send(field(&short), &select);
        kept.send(field(&short), &click(BELOW));
        tinted(&kept.shot(field(&short), &theme))
    };
    let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let through = tinted(&kept.shot(field(&short), &theme));

    let mut fresh = Window::new();
    fresh.send(field(&short), &click(IN_FIELD));
    fresh.send(field(&short), &select);
    fresh.send(field(&short), &click(BELOW));
    let built = tinted(&fresh.shot(field(&short), &theme));

    assert!(
        at_fourteen > 400,
        "a kept selection is drawn: {at_fourteen}"
    );
    assert!(built > at_fourteen, "the words are wider at 18");
    assert_eq!(through, built, "from {at_fourteen} pixels at 14");
}

/// A box is a control high at every interface size, a secret's too, and with an icon and a
/// button in it
#[test]
fn a_box_is_a_control_high_whatever_is_in_it() {
    use crate::view::{Icon, IconButton};
    let mut window = Window::new();
    let short: ShortTextBox = ShortTextBox::starting_with("words");
    let password = PasswordBox::new();
    let picture = || cosmic::widget::icon::from_name("edit-clear-symbolic");
    let button = || IconButton::new(picture(), "Clear", Message::Submit);
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let control = crate::spacing::control_height();
        let with_both = field(&short).icon(Icon::silent(picture())).button(button());
        assert_eq!(window.size_of(with_both).height, control, "{size:?}");
        assert_eq!(window.size_of(secret(&password)).height, control);
        let with_button = secret(&password).button(button());
        assert_eq!(window.size_of(with_button).height, control);
    }
}

/// How wide and how tall the selection is with all of `short` selected in
/// a plain box: the accent inside the box's own border
fn selection_of_all(short: &ShortTextBox, theme: &Theme) -> (usize, usize) {
    let accent = rgb8(theme.cosmic().accent_color().into());
    let mut window = Window::new();
    window.send(field(short), &click(IN_FIELD));
    window.send(field(short), &[press("a", Code::KeyA, Modifiers::CTRL)]);
    let shot = window.shot(field(short), theme);
    let inside: Vec<(usize, usize)> = (3..crate::spacing::control_height() as usize - 3)
        .flat_map(|y| (4..WINDOW.width as usize - 4).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let pixel = shot.at(Point::new(x as f32, y as f32));
            (0..3).all(|i| pixel[i].abs_diff(accent[i]) <= 3)
        })
        .collect();
    let xs = inside.iter().map(|&(x, _)| x);
    let ys = inside.iter().map(|&(_, y)| y);
    (
        xs.clone().max().unwrap_or(0) + 1 - xs.min().unwrap_or(0),
        ys.clone().max().unwrap_or(0) + 1 - ys.min().unwrap_or(0),
    )
}

/// What is typed is in the Interface style at every interface size: all of
/// it selected, the selection is as wide as the words in that style and as
/// tall as the style's line. And in the style's font, which is the
/// interface font of the moment and not the renderer's font of the start:
/// with the interface font another, the selection is as wide as the words
/// in that one.
#[test]
fn what_is_typed_is_in_the_interface_style() {
    use crate::text_style::TextStyle;
    const WORDS: &str = "hello wide world";
    let theme = theme();
    let short: ShortTextBox = ShortTextBox::starting_with(WORDS);
    let holds = |what: &str| {
        let (wide, tall) = selection_of_all(&short, &theme);
        let words = TextStyle::Interface.width_of(WORDS);
        assert!(
            (wide as f32 - words).abs() <= 1.0,
            "{what}: the selection is {wide} wide, the words {words}"
        );
        assert_eq!(tall as f32, TextStyle::Interface.line(), "{what}");
        words
    };
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        holds(&format!("{size:?}"));
    }
    let plain = holds("the font of the start");
    let _font = crate::text_style::tests::WithFont::set(cosmic::iced::Font {
        weight: cosmic::iced::font::Weight::Bold,
        ..TextStyle::Interface.font()
    });
    let bold = holds("another interface font");
    assert!(
        bold > plain + 2.0,
        "the other font is wider: {bold}, {plain}"
    );
}

/// A plain box's sides are 12 (the library's Text box card: "12 px side
/// padding"): what is typed starts where it starts in the toolkit's input
/// given 12 at its sides, four pixels further in than with the toolkit's
/// own 8
#[test]
fn a_plain_fields_sides_are_twelve() {
    /// The first column of the box's middle row with ink in it: the first
    /// that is not the colour just inside the border
    fn first_ink(shot: &Shot) -> Option<usize> {
        let fill = shot.at(Point::new(4.0, 16.0));
        (4..200).find(|&x| {
            let pixel = shot.at(Point::new(x as f32, 16.0));
            (0..3).any(|i| pixel[i].abs_diff(fill[i]) > 60)
        })
    }
    let theme = Theme::light();
    let short: ShortTextBox = ShortTextBox::starting_with("H");
    let mut password = PasswordBox::new();
    password.set("H", Caret::End);
    let toolkit = |side: f32| {
        widget::text_input("", "H")
            .padding([crate::spacing::control_line_inset(), side])
            .size(crate::text_style::TextStyle::Interface.size())
            .line_height(crate::text_style::TextStyle::Interface.line_height())
            .font(crate::text_style::TextStyle::Interface.font())
            .on_input(|_| Message::Submit)
    };
    let twelve = first_ink(&Window::new().shot(toolkit(12.0), &theme));
    let eight = first_ink(&Window::new().shot(toolkit(8.0), &theme));
    assert_eq!(twelve, eight.map(|x| x + 4), "the picture shows the side");
    assert_eq!(
        first_ink(&Window::new().shot(field(&short), &theme)),
        twelve
    );
    assert_eq!(
        first_ink(&Window::new().shot(shown_password(&password), &theme)),
        twelve
    );
}

// ---------------------------------------------------------------------------
// What must survive: the orders of events in which something typed, the way back
// by Undo or a secret could be lost
// ---------------------------------------------------------------------------

fn secret(password: &PasswordBox) -> TextEntry<'_, Message, Secret> {
    TextEntry::secret(password, Message::Box)
}

/// `short` in a window, with the focus and the caret at its end
fn at_the_end_of(short: &ShortTextBox) -> Window {
    let mut window = Window::new();
    window.send(field(short), &click(Point::new(300.0, 16.0)));
    window.send(field(short), &[named(keyboard::key::Named::End, Code::End)]);
    window
}

/// Ctrl with a key that is not a letter, as the window tells it
fn with_ctrl(key_named: keyboard::key::Named, code: Code) -> [(Event, Point); 3] {
    [
        modifiers(Modifiers::CTRL),
        key(Key::Named(key_named), code, Modifiers::CTRL, None),
        modifiers(Modifiers::empty()),
    ]
}

#[test]
fn ctrl_backspace_and_ctrl_delete_take_a_word_each_a_step() {
    use keyboard::key::Named::{Backspace, Delete, Home};
    let mut short: ShortTextBox = ShortTextBox::starting_with("pine elm willow");
    let mut window = at_the_end_of(&short);
    for left in ["pine elm ", "pine "] {
        let (messages, _) = window.send(field(&short), &with_ctrl(Backspace, Code::Backspace));
        apply(&mut short, messages);
        assert_eq!(short.value(), left);
    }
    short.perform(Action::Undo);
    assert_eq!(short.value(), "pine elm ");
    window.send(field(&short), &[named(Home, Code::Home)]);
    let (messages, _) = window.send(field(&short), &with_ctrl(Delete, Code::Delete));
    apply(&mut short, messages);
    assert_eq!(short.value(), " elm ");
}

/// Where the words of a secret begin is not told by what a key takes away
#[test]
fn in_a_password_ctrl_backspace_and_ctrl_delete_go_to_an_end() {
    use keyboard::key::Named::{ArrowLeft, Backspace, Delete, Home};
    for (key, code, left) in [
        (Backspace, Code::Backspace, "w"),
        (Delete, Code::Delete, "pine elm willo"),
    ] {
        let mut window = Window::new();
        let mut password = PasswordBox::new();
        password.set("pine elm willow", Caret::End);
        window.send(secret(&password), &click(IN_FIELD));
        window.send(
            secret(&password),
            &[
                named(keyboard::key::Named::End, Code::End),
                named(ArrowLeft, Code::ArrowLeft),
            ],
        );
        let (messages, _) = window.send(secret(&password), &with_ctrl(key, code));
        for message in messages {
            if let Message::Box(action) = message {
                password.perform(action);
            }
        }
        assert_eq!(password.value(), left);
        window.send(secret(&password), &[named(Home, Code::Home)]);
    }
}

#[test]
fn a_password_is_not_copied_nor_cut() {
    let mut password = PasswordBox::new();
    password.set("willow", Caret::End);
    let mut window = Window::new();
    window.send(secret(&password), &click(IN_FIELD));
    for (letter, code) in [("c", Code::KeyC), ("x", Code::KeyX)] {
        let (messages, _) = window.send(
            secret(&password),
            &[
                modifiers(Modifiers::CTRL),
                press("a", Code::KeyA, Modifiers::CTRL),
                press(letter, code, Modifiers::CTRL),
                modifiers(Modifiers::empty()),
            ],
        );
        assert!(messages.is_empty(), "{messages:?}");
        assert_eq!(window.board.0, None);
    }
}

fn window_event(event: cosmic::iced::window::Event) -> (Event, Point) {
    (Event::Window(event), IN_FIELD)
}

#[test]
fn a_selection_is_seen_when_its_window_goes_behind() {
    use cosmic::iced::window::Event::Unfocused;
    let theme = theme();
    let behind = selected_field(&[window_event(Unfocused)], &theme);
    let (accent, tinted) = accent_and_tint(&theme, behind.at(Point::new(300.0, 16.0)));
    let seen = behind.count(accent).max(behind.count(tinted));
    assert!(seen > 100, "{seen}");
}

/// The application puts another value in the box between two letters: the next letter
/// goes where the application put the caret, and Undo has each on its way back
#[test]
fn what_is_typed_and_what_the_application_puts_there_are_all_on_the_way_back() {
    let mut short: ShortTextBox = ShortTextBox::new();
    let mut window = at_the_end_of(&short);
    for (letter, code) in [("e", Code::KeyE), ("l", Code::KeyL)] {
        let (messages, _) = window.send(field(&short), &[press(letter, code, Modifiers::empty())]);
        apply(&mut short, messages);
    }
    short.replace("willow", Caret::End);
    let (messages, _) = window.send(field(&short), &[press("s", Code::KeyS, Modifiers::empty())]);
    apply(&mut short, messages);
    assert_eq!(short.value(), "willows");
    assert_eq!(undone(&mut short), ["willow", "el", ""]);
}

/// Two letters come before the application has answered the first
#[test]
fn letters_that_come_faster_than_the_application_answers_are_all_there() {
    let mut short: ShortTextBox = ShortTextBox::starting_with("p");
    let mut window = at_the_end_of(&short);
    let letters = [("i", Code::KeyI), ("n", Code::KeyN), ("e", Code::KeyE)];
    let letters = letters.map(|(letter, code)| press(letter, code, Modifiers::empty()));
    let (messages, _) = window.send(field(&short), &letters);
    apply(&mut short, messages);
    assert_eq!(short.value(), "pine");
    assert_eq!(undone(&mut short), ["p"]);
}

/// An input method is in the middle of a word as the application changes the value:
/// what it gives in the end is put in, and what was there is kept
#[test]
fn what_an_input_method_gives_is_put_into_the_value_as_it_is_by_then() {
    use cosmic::iced::advanced::input_method::Event::{Commit, Opened, Preedit};
    let said = |event| (Event::InputMethod(event), IN_FIELD);
    let mut short: ShortTextBox = ShortTextBox::starting_with("elm ");
    let mut window = at_the_end_of(&short);
    let (messages, _) = window.send(
        field(&short),
        &[said(Opened), said(Preedit("pi".into(), Some(2..2)))],
    );
    assert!(messages.is_empty(), "it is not in the value before");
    short.replace("willow ", Caret::End);
    let (messages, _) = window.send(field(&short), &[said(Commit("pine".into()))]);
    apply(&mut short, messages);
    assert_eq!(short.value(), "willow pine");
    assert_eq!(undone(&mut short), ["willow ", "elm "]);
}

/// A paste of several lines: the words are kept apart
#[test]
fn a_paste_of_several_lines_is_one_line_and_one_step() {
    let mut short: ShortTextBox = ShortTextBox::new();
    let mut window = at_the_end_of(&short);
    window.board.0 = Some("pine\nelm\n".into());
    let (messages, _) = window.send(
        field(&short),
        &[
            modifiers(Modifiers::CTRL),
            press("v", Code::KeyV, Modifiers::CTRL),
            modifiers(Modifiers::empty()),
        ],
    );
    apply(&mut short, messages);
    assert_eq!(short.value(), "pine elm");
    assert_eq!(undone(&mut short), [""]);
}

/// The release is told to another window: the pointer that comes back moves nothing
#[test]
fn a_selection_that_was_dragged_as_the_window_went_behind_stays_as_it_was() {
    use cosmic::iced::window::Event::{Focused, Unfocused};
    let mut short: ShortTextBox = ShortTextBox::starting_with("pine elm willow");
    let mut window = Window::new();
    let moved = |x| {
        let at = Point::new(x, 16.0);
        (Event::Mouse(mouse::Event::CursorMoved { position: at }), at)
    };
    window.send(field(&short), &click(Point::new(13.0, 16.0))[..2]);
    window.send(field(&short), &[moved(60.0)]);
    let (messages, _) = window.send(
        field(&short),
        &[window_event(Unfocused), moved(300.0), window_event(Focused)],
    );
    assert!(messages.is_empty());
    let (messages, _) = window.send(field(&short), &[press("x", Code::KeyX, Modifiers::empty())]);
    let edits = apply(&mut short, messages);
    let chosen = edits[0].since.before[0];
    assert!(
        chosen.anchor != chosen.caret && chosen.caret < 15,
        "{chosen:?}"
    );
}

/// Enter held submits once
#[test]
fn enter_that_is_held_submits_once() {
    let short: ShortTextBox = ShortTextBox::new();
    let mut window = at_the_end_of(&short);
    let enter = named(keyboard::key::Named::Enter, Code::Enter);
    let mut held = enter.clone();
    if let (Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }), _) = &mut held {
        *repeat = true;
    }
    let (messages, _) = window.send(field(&short), &[enter, held.clone(), held]);
    assert_eq!(messages, [Message::Submit]);
}

#[path = "text_entry_orders_tests.rs"]
mod orders;
