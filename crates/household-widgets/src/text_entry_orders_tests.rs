// SPDX-License-Identifier: GPL-3.0-only

//! Any order of what a person and an application do to a box, against a plain string with a
//! caret (generated from a seed).
//!
//! A person is faster than an application: several keys can come before what the first of
//! them did is in the next view. So the events here come in batches. All of a batch is heard
//! by one view, and the application answers after it, as the toolkit has it. The plain text
//! has each event done to it at once, in order. The laws are that the two never differ:
//!
//! - What was typed is there once, at the caret, unless the application refused it.
//! - What was taken away (by Undo, by what Enter or Escape does, by the application) never
//!   comes back.
//! - The caret is where the plain one is: a letter at the end of each run says so.

use super::*;
use crate::view::{Kind, Leaf, Level, Part, SearchBox, Value, column, stages};
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{Layout, Shell, Widget, input_method, layout, mouse as pointer};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Rectangle, window};
use std::cell::Cell;
use std::rc::Rc;

/// Numbers from a seed (SplitMix64)
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Which {
    Text,
    Secret,
    Search,
}

/// What happens to the box
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Letter(&'static str),
    /// A word that an input method gives
    Word(&'static str),
    Backspace,
    BackspaceByWords,
    Left,
    /// Shift with the arrow: one more character is selected
    SelectLeft,
    SelectAll,
    Undo,
    Redo,
    Enter,
    Escape,
    /// The window is laid out between two events, with no new view
    LaysOut,
}

const LETTERS: [&str; 6] = ["a", "b", "o", "é", " ", "x"];
const WORDS: [&str; 3] = ["elm", "日本", "tide "];

/// The event `does` is
fn event(does: Does) -> (Event, Point) {
    let ctrl = |letter: &str, code| press(letter, code, Modifiers::CTRL);
    match does {
        Does::Letter(letter) => press(letter, Code::KeyO, Modifiers::empty()),
        Does::Word(word) => (
            Event::InputMethod(input_method::Event::Commit(word.into())),
            IN_FIELD,
        ),
        Does::Backspace => named(Named::Backspace, Code::Backspace),
        Does::BackspaceByWords => key(
            Key::Named(Named::Backspace),
            Code::Backspace,
            Modifiers::CTRL,
            None,
        ),
        Does::Left => named(Named::ArrowLeft, Code::ArrowLeft),
        Does::SelectLeft => key(
            Key::Named(Named::ArrowLeft),
            Code::ArrowLeft,
            Modifiers::SHIFT,
            None,
        ),
        Does::SelectAll => ctrl("a", Code::KeyA),
        Does::Undo => ctrl("z", Code::KeyZ),
        Does::Redo => ctrl("y", Code::KeyY),
        Does::Enter => named(Named::Enter, Code::Enter),
        Does::Escape => named(Named::Escape, Code::Escape),
        Does::LaysOut => (Event::Window(window::Event::Rescaled(1.0)), IN_FIELD),
    }
}

/// A part before the box that counts the events as they come, and has the window laid out
/// where the test asks
#[derive(Value)]
struct Before(crate::view::Unmeasured<Rc<Cell<usize>>>);

impl<'a, M: 'a> Leaf<'a, M> for Before {
    fn view(&self, _: Level) -> Element<'a, M> {
        Element::new(Counts(self.0.0.clone()))
    }
}

struct Counts(Rc<Cell<usize>>);

impl<M> Widget<M, Theme, cosmic::Renderer> for Counts {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(10.0), Length::Fixed(1.0))
    }

    fn layout(&mut self, _: &mut Tree, _: &cosmic::Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(10.0, 1.0))
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: pointer::Cursor,
        _: &cosmic::Renderer,
        _: &mut dyn clipboard::Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        self.0.set(self.0.get() + 1);
        if matches!(event, Event::Window(window::Event::Rescaled(_))) {
            shell.invalidate_layout();
        }
    }

    fn draw(
        &self,
        _: &Tree,
        _: &mut cosmic::Renderer,
        _: &Theme,
        _: &cosmic::iced::advanced::renderer::Style,
        _: Layout<'_>,
        _: pointer::Cursor,
        _: &Rectangle,
    ) {
    }
}

/// What the application keeps
enum Held {
    Text(ShortTextBox),
    Secret(PasswordBox),
}

impl Held {
    fn new(which: Which) -> Self {
        match which {
            Which::Text | Which::Search => Self::Text(ShortTextBox::new()),
            Which::Secret => Self::Secret(PasswordBox::new()),
        }
    }

    fn value(&self) -> &str {
        match self {
            Self::Text(short) => short.value(),
            Self::Secret(password) => password.value(),
        }
    }

    fn place(&self) -> Place {
        match self {
            Self::Text(short) => short.place,
            Self::Secret(password) => password.place,
        }
    }

    fn perform(&mut self, action: Action) {
        match self {
            Self::Text(short) => drop(short.perform(action)),
            Self::Secret(password) => password.perform(action),
        }
    }

    /// The application's own change
    fn replace(&mut self, text: &str) {
        match self {
            Self::Text(short) => short.replace(text, Caret::End),
            Self::Secret(password) if text.is_empty() => drop(password.take()),
            Self::Secret(password) => password.set(text, Caret::End),
        }
    }
}

/// The message, and the number of the event that it was sent in
type Told = (usize, Message);

fn view<'a>(which: Which, held: &'a Held, events: &Rc<Cell<usize>>) -> Element<'a, Told> {
    let at = events.clone();
    let send = move |action| (at.get(), Message::Box(action));
    // `on_submit` takes a message and not a function: its number is not known
    let submit = (usize::MAX, Message::Submit);
    let part: Part<'a, Told> = match (which, held) {
        (Which::Search, Held::Text(short)) => SearchBox::new(short, "Search", send).into(),
        (_, Held::Text(short)) => TextEntry::new(short, send).on_submit(submit).into(),
        (_, Held::Secret(password)) => (TextEntry::secret(password, send).on_submit(submit)).into(),
    };
    let before = Before(crate::view::Unmeasured(events.clone()));
    let before: Part<'a, Told> = crate::view::leaf(before);
    stages(
        [] as [Part<'a, Told>; 0],
        column(Kind::GroupRelated, [part, before]),
    )
    .into()
}

/// The plain text, with each event done to it at once. Its steps are kept by a box of its
/// own, which hears no widget
struct Plain {
    held: Held,
    text: Vec<char>,
    span: Span,
}

impl Plain {
    fn new(which: Which) -> Self {
        Self {
            held: Held::new(which),
            text: Vec::new(),
            span: Span::at(0),
        }
    }

    /// Another like it, with no steps
    fn copy(&self, which: Which) -> Self {
        let mut copy = Self::new(which);
        copy.replace(&self.text.iter().collect::<String>());
        copy.span = self.span;
        copy
    }

    /// `with` in place of the characters `replaced`
    fn edit(&mut self, replaced: Range<usize>, with: &str, by: By) {
        let before = self.span;
        self.text.splice(replaced.clone(), with.chars());
        self.span = Span::at(replaced.start + with.chars().count());
        let edit = super::edit(self.held.place(), replaced, with, before, by);
        self.held.perform(Action::Edit(edit));
        assert_eq!(self.held.value(), self.text.iter().collect::<String>());
    }

    fn does(&mut self, which: Which, does: Does, enter: Option<&str>) {
        let Span { anchor, caret } = self.span;
        match does {
            Does::Left if self.span.selects() => self.span = Span::at(anchor.min(caret)),
            Does::SelectLeft => self.span.caret = caret.saturating_sub(1),
            Does::SelectAll => {
                self.span = Span {
                    anchor: 0,
                    caret: self.text.len(),
                };
            }
            Does::Backspace if self.span.selects() => {
                self.edit(self.span.range(), "", By::Deleted);
            }
            Does::BackspaceByWords if self.span.selects() => {
                self.edit(self.span.range(), "", By::Other);
            }
            Does::Letter(text) | Does::Word(text) => {
                let space = text.ends_with(' ');
                self.edit(self.span.range(), text, By::Typed { space });
            }
            Does::Backspace if caret > 0 => {
                self.edit(caret - 1..caret, "", By::Deleted);
            }
            // All before the caret, where the words of a secret are not told; and the last
            // word, with the spaces after it
            Does::BackspaceByWords if caret > 0 => {
                let text: String = self.text[..caret].iter().collect();
                let from = match which {
                    Which::Secret => 0,
                    _ => cosmic::iced::widget::text_input::Value::new(&text)
                        .previous_start_of_word(caret),
                };
                self.edit(from..caret, "", By::Other);
            }
            Does::Left => self.span = Span::at(caret.saturating_sub(1)),
            Does::Undo | Does::Redo => {
                let Held::Text(short) = &mut self.held else {
                    return;
                };
                let can = match does {
                    Does::Undo => short.can_undo(),
                    _ => short.can_redo(),
                };
                if can {
                    short.perform(match does {
                        Does::Undo => Action::Undo,
                        _ => Action::Redo,
                    });
                    self.text = short.value().chars().collect();
                    self.span = short.place.span;
                }
            }
            Does::Enter => {
                if let Some(text) = enter {
                    self.replace(text);
                }
            }
            Does::Escape => {
                self.edit(0..self.text.len(), "", By::Other);
            }
            Does::Backspace | Does::BackspaceByWords | Does::LaysOut => {}
        }
    }

    fn replace(&mut self, text: &str) {
        if self.held.value() != text || matches!(self.held, Held::Secret(_)) {
            self.held.replace(text);
            self.text = text.chars().collect();
            self.span = Span::at(self.text.len());
        }
    }
}

/// What can happen beside typing, deleting and the arrow
#[derive(Clone, Copy, Debug, Default)]
struct Also {
    /// The application changes the text: by Undo and Redo, by what Enter and Escape do, and
    /// of itself
    changes: bool,
    /// The window is laid out between two events
    layouts: bool,
    /// The application does not do an edit that it is sent
    refusals: bool,
}

/// What is wrong after some batches made from `seed`, with what happened, or nothing
fn wrong(which: Which, also: Also, seed: u64) -> Option<String> {
    let mut random = Random(seed.wrapping_mul(0x5851_F42D_4C95_7F2D) ^ which as u64);
    // What the application does as Enter is pressed: nothing, or it takes what is there, or
    // puts something of its own there
    let enter = [None, Some(""), Some("pine")][random.below(3)];
    let refuses = also.refusals && random.one_in(2);
    let mut app = Held::new(which);
    let mut plain = Plain::new(which);
    let events = Rc::new(Cell::new(0));
    let mut window = Window::new();
    let far = Point::new(300.0, 16.0);
    let press: Vec<Told> = window.send(view(which, &app, &events), &click(far)).0;
    assert!(press.is_empty(), "a press says nothing here");
    let mut happened = Vec::new();
    for batch in 0..7 {
        if also.changes && random.one_in(5) {
            let text = ["", "oak tree"][random.below(2)];
            app.replace(text);
            plain.replace(text);
            happened.push(format!("the application puts {text:?}"));
        }
        let mut all = Vec::new();
        // The box cannot know what the application made of a message before the next view:
        // where an arrow goes from there, and what a word is, is not asked
        let mut is_known = true;
        // What the box has in it as it sees that itself, without what it cannot know
        let mut seen = plain.copy(which);
        for _ in 0..random.below(6) {
            // Nor is it what a press of Backspace takes, unless something was typed before it:
            // a box that seems empty has nothing to take
            let takes = is_known
                || matches!(
                    all.last(),
                    Some((Does::Letter(_) | Does::Word(_) | Does::SelectAll, _))
                );
            let does = match random.below(19) {
                0..6 => Does::Letter(LETTERS[random.below(LETTERS.len())]),
                6 => Does::Word(WORDS[random.below(WORDS.len())]),
                7 | 8 if takes => Does::Backspace,
                9 if is_known => Does::BackspaceByWords,
                10 if is_known => Does::Left,
                11 if also.changes && which != Which::Secret => Does::Undo,
                12 if also.changes && which != Which::Secret => Does::Redo,
                13 if also.changes && which != Which::Search => Does::Enter,
                13 if also.changes && is_known && !seen.text.is_empty() => Does::Escape,
                14 | 15 if is_known => Does::SelectLeft,
                // All that is there by then, whatever it is
                16 if !seen.text.is_empty() => Does::SelectAll,
                _ if also.layouts => Does::LaysOut,
                _ => continue,
            };
            let is_edit = !matches!(
                does,
                Does::LaysOut | Does::Left | Does::SelectLeft | Does::SelectAll
            );
            if !matches!(does, Does::Undo | Does::Redo | Does::Enter) {
                seen.does(which, does, None);
            }
            let is_refused = refuses && is_edit && does != Does::Enter && random.one_in(6);
            is_known &= !is_refused && !matches!(does, Does::Undo | Does::Redo | Does::Enter);
            all.push((does, is_refused));
            if does == Does::SelectAll && !is_known {
                // The next view ends what the box does not know, and a selection with it
                let letter = Does::Letter("s");
                seen.does(which, letter, None);
                all.push((letter, false));
            }
        }
        if batch == 6 {
            all = vec![(Does::Letter("z"), false)];
        }
        events.set(0);
        let handed: Vec<_> = all.iter().map(|(does, _)| event(*does)).collect();
        let (sent, _) = window.send(view(which, &app, &events), &handed);
        let mut submits = (all.iter().enumerate())
            .filter(|(_, (does, _))| *does == Does::Enter)
            .map(|(at, _)| at);
        for (at, message) in sent {
            // The box hears an event before what counts it
            let at = match message {
                Message::Submit => submits.next().expect("an Enter for each"),
                Message::Box(_) => at,
            };
            if all[at].1 {
                continue;
            }
            match message {
                Message::Box(action) => app.perform(action),
                Message::Submit => {
                    if let Some(text) = enter {
                        app.replace(text);
                    }
                }
            }
        }
        for (does, is_refused) in &all {
            if !is_refused {
                plain.does(which, *does, enter);
            }
        }
        happened.push(format!("{all:?}"));
        let text: String = plain.text.iter().collect();
        if app.value() != text {
            return Some(format!(
                "{which:?} {seed}, Enter puts {enter:?}: {:?}, not {text:?}, after\n  {}",
                app.value(),
                happened.join("\n  ")
            ));
        }
        // The frame after it, with the application's answer in the view
        let now = Event::Window(window::Event::RedrawRequested(std::time::Instant::now()));
        let _ = window.send(view(which, &app, &events), &[(now, IN_FIELD)]);
    }
    None
}

/// `also` in every kind of box, from many seeds
fn holds(also: Also) {
    const RUNS: u64 = 400;
    for which in [Which::Text, Which::Secret, Which::Search] {
        let found: Vec<String> = (0..RUNS)
            .filter_map(|seed| wrong(which, also, seed))
            .collect();
        // The shortest says it best
        let shortest = found.iter().min_by_key(|what| what.len());
        assert!(
            found.is_empty(),
            "{} of {RUNS} go wrong with {also:?}. {}",
            found.len(),
            shortest.map_or("", String::as_str)
        );
    }
}

#[test]
fn a_box_is_a_plain_text_with_a_caret() {
    holds(Also::default());
}

#[test]
fn what_the_application_took_away_does_not_come_back() {
    holds(Also {
        changes: true,
        ..Also::default()
    });
}

#[test]
fn a_layout_between_two_letters_loses_neither() {
    holds(Also {
        layouts: true,
        ..Also::default()
    });
}

#[test]
fn a_refused_edit_leaves_the_caret_where_it_was() {
    holds(Also {
        refusals: true,
        ..Also::default()
    });
}

#[test]
fn a_box_is_a_plain_text_whatever_happens_to_it() {
    holds(Also {
        changes: true,
        layouts: true,
        refusals: true,
    });
}
