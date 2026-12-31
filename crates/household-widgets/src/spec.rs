// SPDX-License-Identifier: GPL-3.0-only

//! The specification's test: what a view shows, compared with what the
//! design draws.
//!
//! The design is the household's FigCraft library. Its exporter writes each
//! page as text, a line for every drawn frame and a line for every named
//! part in it (`spec/` at the root of the repository; `spec/export/README.md`
//! says how the files are made). A test reads a page ([`Page::read`]),
//! finds the frame it builds ([`Page::frame`]), shows its view in the
//! frame's room ([`View::shown`](crate::view::View::shown)) with the
//! renderer whose fonts are pinned ([`renderer`]), and asks for every
//! difference ([`compare`]). Each difference prints as one line: the part's
//! path, what the specification says, and what the view shows.
//!
//! ```ignore
//! let page = Page::read(pages::SETTINGS)?;
//! let frame = page.frame(
//!     Some("settings-view"),
//!     Size::new(1600.0, 900.0),
//!     &[("Stage", "1")],
//! )?;
//! let renderer = spec::renderer().ok_or("no renderer")?;
//! let shown = settings(&state).shown(&renderer, frame.room);
//! for difference in compare(&shown, frame) {
//!     println!("{difference}");
//! }
//! ```
//!
//! # What is compared
//!
//! - The stage, counted from 1 as the design counts, and the level, each
//!   where the frame gives one. A frame whose own part is an own root
//!   draws a component, and its stage is that own root's
//!   ([`NamedPart::stage`]); any other frame draws the view's.
//! - The set of name paths, both ways: a part the specification names and
//!   the view does not have, and a part the view names and the
//!   specification does not have. The frame itself is the first of its
//!   parts, where it has a path: the view's part of that path is compared
//!   with the frame's room, kind and words.
//! - Each part's box, to half a pixel, from the frame's top left corner.
//!   The specification has no word for a part that stands in the middle
//!   of width left over ([`Words::centred`]): it is the box that shows
//!   where the part stands.
//! - Each part's kind, where the specification gives one: the kind of the
//!   space in the part's box. An own root has no space of its own and
//!   answers with the kind of the stage it shows; a scroller and a strip
//!   answer with the kind of what they scroll, since a drawing has the
//!   frame that scrolls and its content as one frame
//!   ([`NamedPart::shows`]).
//! - Each word the specification gives, against what the view's part does
//!   ([`Words`]). `share` and `grows` are one statement about width: `fixed`,
//!   `shrinks` or `grows`, and whether it grows (`share=grows` grows). A
//!   part the view told nothing about its width grows where a part in it
//!   does, and otherwise shows no sharing word. `floor` and `cap` are
//!   compared by the measure's name, in which case and the choice among a
//!   space, a hyphen and an underscore do not count (`card column` is
//!   `CARD_COLUMN`). Where the specification says how a part shares, they
//!   are compared both ways: a floor or a cap the view writes and the
//!   drawing lacks is a difference, as one the drawing gives and the view
//!   lacks is. `height` is `ranges` for a part that takes the height
//!   it is given and `fixed` for one that does not. `floorHeight` and
//!   `capHeight` are a scroller's two ends, in lines. `overflow` is which
//!   way the part scrolls. `ownRoot` is whether the part is an own root.
//!   `stage` is the stage a component is drawn in inside a frame, counted
//!   from 1: the stage the view's own root shows there
//!   ([`NamedPart::stage`]); on a part that is no own root in the view
//!   the word is a difference.
//!   `structure` is how the part puts its parts (`row`, `column`, `wrap`),
//!   read as the kind is, from what is in its box.
//! - Where the specification gives a part no word: a part that holds parts
//!   (a row, a column, a wrap, a frame, an own root) follows them and is
//!   not compared; any other part must be fixed in width and take the
//!   height it needs.
//!
//! A word the comparison does not know, and a value it does not know for a
//! word it does, is a difference: nothing the specification says is passed
//! over.
//!
//! A part's texts are read with it ([`DrawnPart::text`]) and are not
//! compared. They are what a view built for the test should say: an
//! example takes its labels' words from them ([`DrawnPart::label`]), and
//! then a label's box is compared with the box the same words were drawn
//! in.
//!
//! # In a build
//!
//! The module is behind the feature `spec`, which an application enables
//! under its dev-dependencies: neither the test fonts nor the reader is in
//! a release build. The kit's own tests have it without the feature.

use crate::spacing::Kind;
use crate::view::{Arranged, Extent, High, Level, Made, NamedPart, Shown, Way, Width, Words};
use cosmic::iced::{Rectangle, Size};
use std::fmt;

pub use crate::test_fonts::renderer;

/// The kit's pages of the specification, as the exporter wrote them: the
/// text [`Page::read`] reads.
pub mod pages {
    /// The composite components.
    pub const COMPOSITES: &str = include_str!("../../../spec/composites.spec");
    /// The composer.
    pub const COMPOSER: &str = include_str!("../../../spec/view-composer.spec");
    /// A conversation.
    pub const CONVERSATION: &str = include_str!("../../../spec/view-conversation.spec");
    /// The lists of conversations.
    pub const CONVERSATION_LISTS: &str = include_str!("../../../spec/view-conversation-lists.spec");
    /// The left panel.
    pub const LEFT_PANEL: &str = include_str!("../../../spec/view-left-panel.spec");
    /// The right panel.
    pub const RIGHT_PANEL: &str = include_str!("../../../spec/view-right-panel.spec");
    /// Settings, and the setting row.
    pub const SETTINGS: &str = include_str!("../../../spec/view-settings.spec");
    /// The tab strip.
    pub const TAB_STRIP: &str = include_str!("../../../spec/view-tab-strip.spec");
}

/// One page of the specification: its frames, in the order of the file.
///
/// A page is made by reading one ([`Page::read`]), and no two of its
/// frames are alike: at one path, in one room, with the same said of both.
/// So a search for a frame finds one or none ([`Page::frame`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The page's name in the library (`View: Settings`).
    pub name: String,
    /// Every frame drawn on it. Private, so that a page with two frames
    /// alike cannot be made.
    frames: Vec<Frame>,
}

/// One drawn frame: a view, or a component, in one room.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The path of its root; none where the design names none.
    pub path: Option<String>,
    /// The stage it draws, counted from 1; none where the design says
    /// none, and the stage is then not compared.
    pub stage: Option<usize>,
    /// The level it draws, by name; none where the design says none.
    pub level: Option<String>,
    /// The room it is drawn in.
    pub room: Size,
    /// The variant properties of the component it draws (`Place` is
    /// `Card`), in the order written.
    pub variant: Vec<(String, String)>,
    /// What the design says of the state it draws (`open` is `Agents`),
    /// in the order written.
    pub facts: Vec<(String, String)>,
    /// Its named parts, in the order of the document. Where the frame has
    /// a path, the first is the frame itself: its path, the whole room
    /// for its box, its kind and its words.
    pub parts: Vec<DrawnPart>,
}

/// One named part as a frame draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPart {
    /// Its name path: the names of the named parts from the frame's root
    /// down, joined by `/`.
    pub path: String,
    /// Its box, from the frame's top left corner.
    pub bounds: Rectangle,
    /// The kind of its space, by name; none where the design gives none.
    pub kind: Option<String>,
    /// Its words, each with its value, in the order written.
    pub layout: Vec<(String, String)>,
    /// The texts written directly in it, and not in a named part inside
    /// it, in the order of the document. None where the part holds no
    /// text of its own, and none where the file was written before the
    /// exporter gave the texts.
    pub text: Vec<String>,
}

/// The words of a label, as a part draws them ([`DrawnPart::label`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelText<'a> {
    /// The title.
    pub title: &'a str,
    /// The description, where the label has one.
    pub description: Option<&'a str>,
}

/// A part that does not draw a label's texts ([`DrawnPart::label`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotALabel {
    /// The part's name path.
    pub path: String,
    /// How many texts it draws.
    pub texts: usize,
}

impl fmt::Display for NotALabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` draws {} texts, and a label draws its title, or its title and its description",
            self.path, self.texts
        )
    }
}

impl std::error::Error for NotALabel {}

/// Why a text is not a page of the specification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed {
    /// The line, counted from 1.
    pub line: usize,
    /// What is wrong with it.
    pub why: String,
}

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

impl std::error::Error for Malformed {}

/// A search for a frame the page does not draw ([`Page::frame`]).
#[derive(Clone, Debug, PartialEq)]
pub struct NoFrame {
    /// The page searched.
    pub page: String,
    /// The path asked for.
    pub path: Option<String>,
    /// The room asked for.
    pub room: Size,
    /// What was asked to be said of the frame, and nothing else: its
    /// variant properties and its facts.
    pub with: Vec<(String, String)>,
    /// What is said of each frame the page draws at that path in that
    /// room, in the order of the page: what a search there may ask for.
    pub there: Vec<Vec<(String, String)>>,
}

impl fmt::Display for NoFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // What is said of a frame, as the files write it; `nothing` for a
        // frame of which nothing is said.
        let said = |f: &mut fmt::Formatter<'_>, pairs: &[(String, String)]| {
            if pairs.is_empty() {
                return f.write_str("nothing");
            }
            f.write_str("`")?;
            for (at, (key, value)) in pairs.iter().enumerate() {
                if at > 0 {
                    f.write_str(";")?;
                }
                write!(f, "{key}={value}")?;
            }
            f.write_str("`")
        };
        write!(
            f,
            "page `{}` has no frame `{}` of {}x{} of which exactly ",
            self.page,
            self.path.as_deref().unwrap_or(MISSING),
            number(self.room.width),
            number(self.room.height),
        )?;
        said(f, &self.with)?;
        f.write_str(" is said")?;
        for (at, there) in self.there.iter().enumerate() {
            f.write_str(if at == 0 {
                "; of those drawn there is said "
            } else {
                ", "
            })?;
            said(f, there)?;
        }
        Ok(())
    }
}

impl std::error::Error for NoFrame {}

/// How the files write a field that is missing.
const MISSING: &str = "-";

impl Page {
    /// Reads a page from the exporter's text.
    ///
    /// The text is lines of fields with tabs between them. A line that
    /// begins `#` is a note, and the note `# page` names the page. A
    /// `frame` line starts a frame and the `part` lines after it are that
    /// frame's parts. Anything else is an error, with its line: a file
    /// that is half understood would be compared half. Two frames alike
    /// are an error too, at the second ([`Page`]).
    ///
    /// The last field of a `frame` line and of a `part` line is the
    /// part's texts ([`DrawnPart::text`]). A line may end before it: the
    /// files written before the exporter gave the texts have none.
    pub fn read(text: &str) -> Result<Self, Malformed> {
        let mut name = None;
        // Each frame with the line it begins on.
        let mut frames: Vec<(usize, Frame)> = Vec::new();
        let mut lines = 0_usize;
        for line in text.lines() {
            lines = lines.saturating_add(1);
            let wrong = |why: String| Malformed { line: lines, why };
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                [] | [""] => {}
                ["# page", page] => name = Some((*page).to_owned()),
                [note, ..] if note.starts_with('#') => {}
                [
                    "frame",
                    path,
                    stage,
                    level,
                    room,
                    variant,
                    facts,
                    kind,
                    layout,
                    text @ ..,
                ] if text.len() <= 1 => {
                    let path = given(path).map(str::to_owned);
                    let stage = match given(stage) {
                        None => None,
                        Some(stage) => Some(stage.parse::<usize>().map_err(|_| {
                            wrong(format!("a stage is a whole number or `-`, not `{stage}`"))
                        })?),
                    };
                    let room = room
                        .split_once('x')
                        .and_then(|(width, height)| {
                            Some(Size::new(length(width)?, length(height)?))
                        })
                        .ok_or_else(|| {
                            wrong(format!("a room is written `WIDTHxHEIGHT`, not `{room}`"))
                        })?;
                    let root = match &path {
                        None => None,
                        Some(path) => Some(DrawnPart {
                            path: path.clone(),
                            bounds: Rectangle::new(cosmic::iced::Point::ORIGIN, room),
                            kind: given(kind).map(str::to_owned),
                            layout: pairs(layout).map_err(wrong)?,
                            text: texts(text).map_err(wrong)?,
                        }),
                    };
                    let frame = Frame {
                        path,
                        stage,
                        level: given(level).map(str::to_owned),
                        room,
                        variant: pairs(variant).map_err(wrong)?,
                        facts: pairs(facts).map_err(wrong)?,
                        parts: root.into_iter().collect(),
                    };
                    // No two frames of a page are alike: a test finds its
                    // frame by its path, its room and what is said of it,
                    // and could not tell two such apart.
                    if let Some((line, _)) = frames.iter().find(|(_, other)| other.alike(&frame)) {
                        return Err(wrong(format!(
                            "this frame and the one on line {line} are alike: both are `{}` of \
                             {}x{}, and the same is said of both",
                            frame.path.as_deref().unwrap_or(MISSING),
                            number(frame.room.width),
                            number(frame.room.height),
                        )));
                    }
                    frames.push((lines, frame));
                }
                ["part", path, x, y, width, height, kind, layout, text @ ..] if text.len() <= 1 => {
                    let Some((_, frame)) = frames.last_mut() else {
                        return Err(wrong("a part stands before any frame".to_owned()));
                    };
                    let Some(path) = given(path) else {
                        return Err(wrong("a part has no path".to_owned()));
                    };
                    let (Some(x), Some(y), Some(width), Some(height)) =
                        (coordinate(x), coordinate(y), length(width), length(height))
                    else {
                        return Err(wrong(format!(
                            "a box is two numbers and two lengths, not `{x}`, `{y}`, `{width}`, `{height}`"
                        )));
                    };
                    frame.parts.push(DrawnPart {
                        path: path.to_owned(),
                        bounds: Rectangle {
                            x,
                            y,
                            width,
                            height,
                        },
                        kind: given(kind).map(str::to_owned),
                        layout: pairs(layout).map_err(wrong)?,
                        text: texts(text).map_err(wrong)?,
                    });
                }
                ["frame", ..] => {
                    return Err(wrong(format!(
                        "a frame line has 9 fields, or 10 with its text, and this has {}",
                        fields.len()
                    )));
                }
                ["part", ..] => {
                    return Err(wrong(format!(
                        "a part line has 8 fields, or 9 with its text, and this has {}",
                        fields.len()
                    )));
                }
                [other, ..] => {
                    return Err(wrong(format!(
                        "a line begins `frame`, `part` or `#`, and this begins `{other}`"
                    )));
                }
            }
        }
        let Some(name) = name else {
            return Err(Malformed {
                line: lines,
                why: "the text ends, and no line `# page` has named its page".to_owned(),
            });
        };
        Ok(Self {
            name,
            frames: frames.into_iter().map(|(_, frame)| frame).collect(),
        })
    }

    /// Every frame drawn on the page, in the order of the file.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// The one frame at `path` drawn in `room` of which exactly `with` is
    /// said: its variant properties and its facts together, in any order.
    ///
    /// A path and a room are enough for a frame of which nothing more is
    /// said (`&[]`). A component is drawn in the same room in several
    /// variants, and a view in several states, and what is said of each
    /// frame tells them apart (`&[("Stage", "1"), ("Place", "Card")]`; a
    /// frame that draws a stage says it among its variant properties).
    /// All of it is asked for: a frame may differ from its neighbour only
    /// in that one thing more is said of it, so a frame of which more is
    /// said than is asked for is not the one meant. No two frames of a
    /// page are alike, so there is one such frame or none; the error for
    /// none says what is said of each frame drawn at that path in that
    /// room.
    pub fn frame(
        &self,
        path: Option<&str>,
        room: Size,
        with: &[(&str, &str)],
    ) -> Result<&Frame, NoFrame> {
        let there = || {
            self.frames
                .iter()
                .filter(|frame| frame.path.as_deref() == path && frame.room == room)
        };
        there()
            .find(|frame| frame.is_said(with))
            .ok_or_else(|| NoFrame {
                page: self.name.clone(),
                path: path.map(str::to_owned),
                room,
                with: with
                    .iter()
                    .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                    .collect(),
                there: there()
                    .map(|frame| frame.said().cloned().collect())
                    .collect(),
            })
    }
}

impl Frame {
    /// What the design says of the frame beyond its path and its room,
    /// each a key and its value: its variant properties, then its facts.
    fn said(&self) -> impl Iterator<Item = &(String, String)> {
        self.variant.iter().chain(&self.facts)
    }

    /// Whether exactly `with` is said of the frame, in any order: each
    /// pair of `with` is said, and each pair said is in `with`.
    fn is_said(&self, with: &[(&str, &str)]) -> bool {
        let same =
            |said: &(String, String), asked: &(&str, &str)| said.0 == asked.0 && said.1 == asked.1;
        with.iter()
            .all(|asked| self.said().any(|said| same(said, asked)))
            && self
                .said()
                .all(|said| with.iter().any(|asked| same(said, asked)))
    }

    /// Whether a search could not tell this frame from `other`: the same
    /// path, the same room, and the same said of both.
    fn alike(&self, other: &Self) -> bool {
        let said: Vec<(&str, &str)> = other
            .said()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        self.path == other.path && self.room == other.room && self.is_said(&said)
    }

    /// The part at `path`, as this frame draws it.
    pub fn part(&self, path: &str) -> Option<&DrawnPart> {
        self.parts.iter().find(|part| part.path == path)
    }
}

impl DrawnPart {
    /// The words of the label this part draws: its first text is the
    /// title, and its second, where it has one, the description.
    ///
    /// This is how an example takes its words from a page. It builds each
    /// label from the texts of the part that draws it (a heading from the
    /// part it heads, a row's title and description from the row's
    /// `label`), so that the label has the drawn words and is as high at
    /// each width as they make it, and its box is compared honestly. A
    /// part with no text of its own, or with more than two, draws no
    /// label, and the error says how many it has.
    pub fn label(&self) -> Result<LabelText<'_>, NotALabel> {
        match self.text.as_slice() {
            [title] => Ok(LabelText {
                title,
                description: None,
            }),
            [title, description] => Ok(LabelText {
                title,
                description: Some(description),
            }),
            texts => Err(NotALabel {
                path: self.path.clone(),
                texts: texts.len(),
            }),
        }
    }

    /// The value of the word `key`, where the part has it.
    pub fn word(&self, key: &str) -> Option<&str> {
        self.layout
            .iter()
            .find(|(word, _)| word == key)
            .map(|(_, value)| value.as_str())
    }
}

/// A field, unless it is the mark of a missing one.
fn given(field: &str) -> Option<&str> {
    (field != MISSING).then_some(field)
}

/// A coordinate: a number that is finite.
fn coordinate(field: &str) -> Option<f32> {
    field.parse::<f32>().ok().filter(|value| value.is_finite())
}

/// A length: a coordinate that is not negative.
fn length(field: &str) -> Option<f32> {
    coordinate(field).filter(|value| *value >= 0.0)
}

/// The pairs of a field written `key=value;key=value`; none for a missing
/// field. A value may hold `=`, and a key may not.
fn pairs(field: &str) -> Result<Vec<(String, String)>, String> {
    let Some(field) = given(field) else {
        return Ok(Vec::new());
    };
    field
        .split(';')
        .map(|pair| {
            pair.split_once('=')
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .ok_or_else(|| format!("`{pair}` is not written `key=value`"))
        })
        .collect()
}

/// What parts two texts in a field: a pilcrow with a space each side.
const BETWEEN_TEXTS: &str = " ¶ ";

/// The texts of a line's last field, where the line has one: none for a
/// line that ends before it, and none for a field that is missing. (The
/// exporter writes no part whose whole text is `-`.)
fn texts(field: &[&str]) -> Result<Vec<String>, String> {
    match field.first().copied().and_then(given) {
        None => Ok(Vec::new()),
        Some(field) => field.split(BETWEEN_TEXTS).map(text).collect(),
    }
}

/// One text, from how the field writes it. A tab parts fields, a new line
/// parts lines and a pilcrow parts texts, so a text is written with none
/// of them: after a backslash, `t` is a tab, `n` a new line, `p` a
/// pilcrow, and `\` the backslash itself.
fn text(written: &str) -> Result<String, String> {
    let mut text = String::with_capacity(written.len());
    let mut characters = written.chars();
    while let Some(character) = characters.next() {
        text.push(match character {
            '\\' => match characters.next() {
                Some('\\') => '\\',
                Some('t') => '\t',
                Some('n') => '\n',
                Some('p') => '¶',
                Some(other) => {
                    return Err(format!(
                        "in a text a backslash is followed by `\\`, `t`, `n` or `p`, not by `{other}`"
                    ));
                }
                None => {
                    return Err("a text ends in a backslash that escapes nothing".to_owned());
                }
            },
            '¶' => {
                return Err(
                    "a pilcrow in a text is written `\\p`, and between two texts it has a space \
                     each side"
                        .to_owned(),
                );
            }
            other => other,
        });
    }
    Ok(text)
}

/// One thing the view shows otherwise than the specification says.
///
/// It prints as one line: the path, what differs, what the specification
/// says and what the view shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// The part's name path; the frame's for its stage and its level, and
    /// `-` for those of a frame without a path.
    pub path: String,
    /// What differs.
    pub what: What,
    /// What the specification says.
    pub spec: String,
    /// What the view shows of it.
    pub view: Seen,
}

/// What differs ([`Difference::what`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The stage shown.
    Stage,
    /// The level shown.
    Level,
    /// The specification names the part and the view has none of that
    /// path.
    OnlyInSpec,
    /// The view names the part and the specification has none of that
    /// path.
    OnlyInView,
    /// The part's box.
    Box,
    /// The kind of the part's space.
    Kind,
    /// A word of the specification's, by its name (`share`, `floor`).
    Word(String),
}

/// What the view shows where the specification says something
/// ([`Difference::view`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The view shows this instead.
    Shows(String),
    /// The specification's word is one the comparison does not know, so
    /// nothing of the view was compared with it.
    WordNotKnown,
    /// The word is known and its value is not.
    ValueNotKnown,
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stage => "stage",
            Self::Level => "level",
            Self::OnlyInSpec => "only in the spec",
            Self::OnlyInView => "only in the view",
            Self::Box => "box",
            Self::Kind => "kind",
            Self::Word(word) => word,
        })
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}: the spec says {}, ",
            self.path, self.what, self.spec
        )?;
        match &self.view {
            Seen::Shows(view) => write!(f, "the view shows {view}"),
            Seen::WordNotKnown => f.write_str("a word the comparison does not know"),
            Seen::ValueNotKnown => f.write_str("a value the comparison does not know"),
        }
    }
}

/// Every difference between what a view showed and the frame that draws
/// it, in the specification's order: the stage, the level, then each part
/// the frame names, then the parts only the view names.
///
/// The view is shown in the frame's room by the caller
/// (`view.shown(renderer, frame.room)`). The module's head says what is
/// compared and how each word is read.
pub fn compare<'a, Message: 'a>(shown: &Shown<'a, Message>, frame: &Frame) -> Vec<Difference> {
    let mut differences = Vec::new();
    let root = frame.path.as_deref().unwrap_or(MISSING);
    let parts = shown.parts();
    if let Some(stage) = frame.stage {
        // A frame whose own part is an own root draws a component, and
        // its stage is that own root's: the component chooses it by the
        // room, inside a view that has one stage. Any other frame draws
        // the view's stage.
        let own = parts
            .iter()
            .find(|named| frame.path.as_deref() == Some(named.path.as_str()))
            .and_then(|named| named.stage);
        // The view counts its stages from 0, and the design from 1.
        let view = own.or(shown.stage()).map(|stage| stage.saturating_add(1));
        if view != Some(stage) {
            differences.push(Difference {
                path: root.to_owned(),
                what: What::Stage,
                spec: stage.to_string(),
                view: Seen::Shows(view.map_or_else(|| NOTHING.to_owned(), |v| v.to_string())),
            });
        }
    }
    if let Some(level) = &frame.level {
        let view = shown.level().map(level_name);
        if view != Some(level.as_str()) {
            differences.push(Difference {
                path: root.to_owned(),
                what: What::Level,
                spec: level.clone(),
                view: Seen::Shows(view.unwrap_or(NOTHING).to_owned()),
            });
        }
    }
    for part in &frame.parts {
        let mut named = parts
            .iter()
            .filter(|named| named.path == part.path)
            .peekable();
        if named.peek().is_none() {
            let mut spec = bounds(part.bounds);
            if let Some(kind) = &part.kind {
                spec.push(' ');
                spec.push_str(kind);
            }
            differences.push(Difference {
                path: part.path.clone(),
                what: What::OnlyInSpec,
                spec,
                view: Seen::Shows(NOTHING.to_owned()),
            });
        }
        // A path the view uses twice is a mistake its own check names;
        // here each part of that path is compared.
        for named in named {
            let mut differs = |what: What, spec: String, view: Seen| {
                differences.push(Difference {
                    path: part.path.clone(),
                    what,
                    spec,
                    view,
                });
            };
            if !same_box(part.bounds, named.bounds) {
                differs(
                    What::Box,
                    bounds(part.bounds),
                    Seen::Shows(bounds(named.bounds)),
                );
            }
            if let Some(kind) = &part.kind {
                // The kind of the space in the part's box: its own, or
                // that of what it shows (`NamedPart::shows`).
                let view = named.shows.kind().map(kind_name);
                if view != Some(kind.as_str()) {
                    differs(
                        What::Kind,
                        kind.clone(),
                        Seen::Shows(
                            view.map_or_else(
                                || format!("none ({})", shown_as(named)),
                                str::to_owned,
                            ),
                        ),
                    );
                }
            }
            for (word, spec, view) in word_differences(part, named) {
                differs(What::Word(word), spec, view);
            }
        }
    }
    for named in &parts {
        if frame.part(&named.path).is_none() {
            differences.push(Difference {
                path: named.path.clone(),
                what: What::OnlyInView,
                spec: NOTHING.to_owned(),
                view: Seen::Shows(bounds(named.bounds)),
            });
        }
    }
    differences
}

/// What a side shows where it has nothing.
const NOTHING: &str = "nothing";

/// How far a box may be from the drawn one, each of its four numbers.
const TOLERANCE: f32 = 0.5;

fn same_box(spec: Rectangle, view: Rectangle) -> bool {
    [
        (spec.x, view.x),
        (spec.y, view.y),
        (spec.width, view.width),
        (spec.height, view.height),
    ]
    .iter()
    .all(|(spec, view)| (spec - view).abs() <= TOLERANCE)
}

/// A box as a difference prints it: `x,y WIDTHxHEIGHT`.
fn bounds(bounds: Rectangle) -> String {
    format!(
        "{},{} {}x{}",
        number(bounds.x),
        number(bounds.y),
        number(bounds.width),
        number(bounds.height)
    )
}

/// A number to a hundredth, without the zeros that say nothing.
fn number(value: f32) -> String {
    let written = format!("{value:.2}");
    match written.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".to_owned(),
        written => written.to_owned(),
    }
}

/// A kind's name, as the design writes it.
fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Page => "Page",
        Kind::Card => "Card",
        Kind::InputCard => "InputCard",
        Kind::InformationCard => "InformationCard",
        Kind::Popup => "Popup",
        Kind::Dialog => "Dialog",
        Kind::LowDialog => "LowDialog",
        Kind::Toast => "Toast",
        Kind::Notice => "Notice",
        Kind::DenseRow => "DenseRow",
        Kind::ListRow => "ListRow",
        Kind::MenuRow => "MenuRow",
        Kind::GroupRelated => "GroupRelated",
        Kind::GroupSeparate => "GroupSeparate",
        Kind::Toolbar => "Toolbar",
        Kind::Tab => "Tab",
        Kind::Header => "Header",
        Kind::Panel => "Panel",
        Kind::SettingsSection => "SettingsSection",
        Kind::SettingsCard => "SettingsCard",
        Kind::SettingRow => "SettingRow",
        Kind::PanelSettingRow => "PanelSettingRow",
        Kind::RowList => "RowList",
        Kind::Field => "Field",
        Kind::Indented => "Indented",
        Kind::SettingUnder => "SettingUnder",
        Kind::PanelSettingUnder => "PanelSettingUnder",
        Kind::Sample => "Sample",
    }
}

/// A level's name, as the design writes it.
fn level_name(level: Level) -> &'static str {
    match level {
        Level::Preferred => "Preferred",
        Level::Mild => "Mild",
        Level::Strong => "Strong",
        Level::AllPermitted => "AllPermitted",
    }
}

/// What a part was made as, in words, for the view's side of a difference.
fn made_as(made: Made) -> &'static str {
    match made {
        Made::Unconverted => "a part of the layout module, which the view's words do not describe",
        Made::Component => "a component",
        Made::Container {
            arranged: Arranged::Row | Arranged::RowTopAligned,
            ..
        } => "a row",
        Made::Container {
            arranged: Arranged::Column,
            ..
        } => "a column",
        Made::Container {
            arranged: Arranged::Wrap,
            ..
        } => "a wrap",
        Made::Frame(_) => "a frame",
        Made::Scroller { .. } => "a scroller",
        Made::Sideways { .. } => "a strip that scrolls sideways",
        Made::OwnRoot => "an own root",
    }
}

/// What a part is and what it shows in its box, in words: `an own root,
/// which shows a column`. A part that shows itself is what it was made as.
fn shown_as(part: &NamedPart) -> String {
    if part.shows == part.words.made {
        made_as(part.words.made).to_owned()
    } else {
        format!(
            "{}, which shows {}",
            made_as(part.words.made),
            made_as(part.shows)
        )
    }
}

/// How a part puts its parts, in the specification's word for it
/// (`structure`); none for a part that puts no parts.
fn structure(made: Made) -> Option<&'static str> {
    match made {
        Made::Container { arranged, .. } => Some(match arranged {
            Arranged::Row | Arranged::RowTopAligned => "row",
            Arranged::Column => "column",
            Arranged::Wrap => "wrap",
        }),
        Made::Unconverted
        | Made::Component
        | Made::Frame(_)
        | Made::Scroller { .. }
        | Made::Sideways { .. }
        | Made::OwnRoot => None,
    }
}

/// Whether the specification's name for a measure is the code's: case does
/// not count, and a space, a hyphen and an underscore are one character
/// (`card column` is `CARD_COLUMN`).
fn same_measure(spec: &str, code: &str) -> bool {
    let plain = |name: &str| -> Vec<char> {
        name.chars()
            .map(|c| match c {
                '_' | '-' => ' ',
                c => c.to_ascii_lowercase(),
            })
            .collect()
    };
    plain(spec) == plain(code)
}

/// A height the specification writes in lines (`3 lines`, `1 line`).
fn in_lines(value: &str) -> Option<Extent<High>> {
    let (count, unit) = value.split_once(' ')?;
    matches!(unit, "line" | "lines").then_some(())?;
    count.parse::<u16>().ok().map(Extent::lines)
}

/// The two ends a scroller ranges between in height: its least, and its
/// most where it was told one. None for a part that is no scroller down.
fn ends(made: Made) -> Option<(Extent<High>, Option<Extent<High>>)> {
    match made {
        Made::Scroller { from, up_to } => Some((from, up_to)),
        Made::Unconverted
        | Made::Component
        | Made::Container { .. }
        | Made::Frame(_)
        | Made::Sideways { .. }
        | Made::OwnRoot => None,
    }
}

/// How a part shares width: the sharing word, and whether it grows. It is
/// what the specification's `share` and `grows` say together, and what a
/// view's [`Width`] says in one value.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Sharing<'a> {
    /// `fixed`, `shrinks` or `grows`; none where no word is said.
    share: Option<&'a str>,
    grows: bool,
}

impl Sharing<'_> {
    /// What the view's part does.
    fn of(words: &Words) -> Self {
        let share = match words.width {
            Some(Width::Fixed | Width::FixedAndGrows) => Some("fixed"),
            Some(Width::Shrinks { .. }) => Some("shrinks"),
            Some(Width::Grows) => Some("grows"),
            // Told nothing, it follows its parts: it grows where one of
            // them does, and that is all its words say of its width.
            None => words.grows().then_some("grows"),
        };
        Sharing {
            share,
            grows: words.grows(),
        }
    }
}

impl fmt::Display for Sharing<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.share, self.grows) {
            (Some("grows"), _) => f.write_str("grows"),
            (Some(share), true) => write!(f, "{share}, and grows"),
            (Some(share), false) => f.write_str(share),
            (None, true) => f.write_str("no sharing word, and grows"),
            (None, false) => f.write_str("no sharing word"),
        }
    }
}

/// A floor or a cap as a view's part has it.
enum Limit {
    /// A named measure, by its name.
    Measure(&'static str),
    /// A floor that is no named measure, in pixels.
    Pixels(f32),
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Measure(name) => f.write_str(name),
            Self::Pixels(pixels) => write!(
                f,
                "a floor of {} px that is no named measure",
                number(*pixels)
            ),
        }
    }
}

/// The differences in a part's words: each with the word's name, what the
/// specification says and what the view shows.
fn word_differences(part: &DrawnPart, named: &NamedPart) -> Vec<(String, String, Seen)> {
    let words = &named.words;
    let mut differences = Vec::new();
    let mut differs = |word: &str, spec: String, view: Seen| {
        differences.push((word.to_owned(), spec, view));
    };
    let shown = Sharing::of(words);
    let height = |takes: bool| {
        if takes {
            "takes the height it is given"
        } else {
            "takes the height it needs"
        }
    };

    if part.layout.is_empty() {
        // No word: a part that holds parts follows them, and any other is
        // fixed and takes the height it needs.
        match words.made {
            Made::Container { .. } | Made::Frame(_) | Made::OwnRoot => {}
            Made::Unconverted | Made::Component | Made::Scroller { .. } | Made::Sideways { .. } => {
                if words.width != Some(Width::Fixed) {
                    differs(
                        "share",
                        "no word, which is fixed".to_owned(),
                        Seen::Shows(format!("{shown} ({})", made_as(words.made))),
                    );
                }
                if words.takes_height() {
                    differs(
                        "height",
                        "no word, which is the height it needs".to_owned(),
                        Seen::Shows(height(true).to_owned()),
                    );
                }
            }
        }
        return differences;
    }

    // `share` and `grows` are one statement.
    let share = part.word("share");
    let grows = part.word("grows");
    if share.is_some() || grows.is_some() {
        let said = Sharing {
            share,
            grows: share == Some("grows") || grows == Some("true"),
        };
        let unknown = [
            share.filter(|share| !matches!(*share, "fixed" | "shrinks" | "grows")),
            grows.filter(|grows| !matches!(*grows, "true" | "false")),
        ];
        for (word, value) in ["share", "grows"].into_iter().zip(unknown) {
            if let Some(value) = value {
                differs(word, value.to_owned(), Seen::ValueNotKnown);
            }
        }
        if unknown == [None, None]
            && ((share.is_some() && said != shown) || said.grows != shown.grows)
        {
            differs(
                "share",
                said.to_string(),
                Seen::Shows(format!("{shown} ({})", made_as(words.made))),
            );
        }
    }

    // A floor and a cap are compared both ways where the frame says how
    // the part shares: one the frame gives and the view lacks or has
    // otherwise, and one the view writes and the frame lacks. A frame that
    // gives a part no `share` has not described its width, and then only a
    // floor or a cap it does give is compared.
    let floor = match words.width {
        Some(Width::Shrinks { floor, .. }) => Some(match floor.as_measure() {
            Some(measure) => Limit::Measure(measure.name()),
            None => Limit::Pixels(floor.pixels()),
        }),
        Some(Width::Fixed | Width::FixedAndGrows | Width::Grows) | None => None,
    };
    let cap = words.cap.map(|cap| Limit::Measure(cap.name()));
    for (word, none, view) in [("floor", "no floor", floor), ("cap", "no cap", cap)] {
        let said = part.word(word);
        let same = match (said, &view) {
            (None, None) => true,
            (None, Some(_)) => share.is_none(),
            (Some(said), Some(Limit::Measure(name))) => same_measure(said, name),
            (Some(_), Some(Limit::Pixels(_)) | None) => false,
        };
        if !same {
            differs(
                word,
                said.unwrap_or(none).to_owned(),
                Seen::Shows(view.map_or_else(|| none.to_owned(), |limit| limit.to_string())),
            );
        }
    }

    for (word, value) in &part.layout {
        match word.as_str() {
            "share" | "grows" | "floor" | "cap" => {}
            "height" => match value.as_str() {
                "ranges" | "fixed" => {
                    if words.takes_height() != (value == "ranges") {
                        differs(
                            "height",
                            value.clone(),
                            Seen::Shows(height(words.takes_height()).to_owned()),
                        );
                    }
                }
                _ => differs("height", value.clone(), Seen::ValueNotKnown),
            },
            "floorHeight" => match in_lines(value) {
                Some(lines) => {
                    let from = ends(words.made).map(|(from, _)| from);
                    if from != Some(lines) {
                        differs(
                            "floorHeight",
                            value.clone(),
                            Seen::Shows(from.map_or_else(
                                || format!("no least height ({})", made_as(words.made)),
                                |from| format!("{} px", number(from.pixels())),
                            )),
                        );
                    }
                }
                None => differs("floorHeight", value.clone(), Seen::ValueNotKnown),
            },
            "capHeight" => match in_lines(value) {
                Some(lines) => {
                    let up_to = ends(words.made).and_then(|(_, up_to)| up_to);
                    if up_to != Some(lines) {
                        differs(
                            "capHeight",
                            value.clone(),
                            Seen::Shows(up_to.map_or_else(
                                || format!("no most height ({})", made_as(words.made)),
                                |up_to| format!("{} px", number(up_to.pixels())),
                            )),
                        );
                    }
                }
                None => differs("capHeight", value.clone(), Seen::ValueNotKnown),
            },
            "overflow" => {
                let said = match value.as_str() {
                    "scrolls" => Some(Way::Down),
                    "scrolls sideways" => Some(Way::Sideways),
                    _ => None,
                };
                if said.is_none() {
                    differs("overflow", value.clone(), Seen::ValueNotKnown);
                } else if words.made.scrolls() != said {
                    differs(
                        "overflow",
                        value.clone(),
                        Seen::Shows(
                            match words.made.scrolls() {
                                Some(Way::Down) => "scrolls",
                                Some(Way::Sideways) => "scrolls sideways",
                                None => "does not scroll",
                            }
                            .to_owned(),
                        ),
                    );
                }
            }
            "ownRoot" => match value.as_str() {
                "true" | "false" => {
                    if (words.made == Made::OwnRoot) != (value == "true") {
                        differs(
                            "ownRoot",
                            value.clone(),
                            Seen::Shows(made_as(words.made).to_owned()),
                        );
                    }
                }
                _ => differs("ownRoot", value.clone(), Seen::ValueNotKnown),
            },
            "stage" => match value.parse::<usize>() {
                // The stage the part is drawn in, counted from 1 as a
                // frame's own stage is: the stage its own root shows
                // (`NamedPart::stage`, from 0). A part that is no own
                // root has no stage.
                Ok(said) => {
                    let view = named.stage.map(|stage| stage.saturating_add(1));
                    if view != Some(said) {
                        differs(
                            "stage",
                            value.clone(),
                            Seen::Shows(view.map_or_else(
                                || format!("no stage ({})", made_as(words.made)),
                                |view| view.to_string(),
                            )),
                        );
                    }
                }
                Err(_) => differs("stage", value.clone(), Seen::ValueNotKnown),
            },
            "structure" => match value.as_str() {
                // How the frame puts its parts, which for a part that
                // shows another in its box is how that one does
                // (`NamedPart::shows`).
                "row" | "column" | "wrap" => {
                    if structure(named.shows) != Some(value.as_str()) {
                        differs("structure", value.clone(), Seen::Shows(shown_as(named)));
                    }
                }
                _ => differs("structure", value.clone(), Seen::ValueNotKnown),
            },
            _ => differs(word, value.clone(), Seen::WordNotKnown),
        }
    }
    differences
}

#[cfg(test)]
#[path = "spec_tests.rs"]
mod tests;
