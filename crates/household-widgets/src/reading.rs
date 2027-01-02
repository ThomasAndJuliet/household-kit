// SPDX-License-Identifier: GPL-3.0-only

//! A text that is read: what it says, where its letters stand, and what is
//! drawn with them.
//!
//! Each text that a leaf of the view layer shows is one widget, [`read`], round
//! the widget that draws it. It knows two things:
//!
//! - **what the text says** ([`Reads`]): its source, the words of a passage of
//!   that as they are copied, and the word round a place. This is the leaf's value
//!   and needs no layout;
//! - **where its letters stand** ([`Block`]): the paragraphs that were shaped for
//!   drawing are asked which place is under a point and which boxes a passage
//!   covers. Nothing is measured a second time, so the answers cannot be others
//!   than what is seen.
//!
//! A **place** is a byte of the text's source and a **passage** a range of them, on
//! the boundaries of letters. So a passage is the same after another width.
//!
//! # A mark and a selection are one thing
//!
//! Both are boxes of a passage. The marks of a search ([`SearchWords`]) lie behind
//! the letters. What is selected lies over the marks, and its letters are drawn
//! again on it, in the colour that is read on the tint
//! ([`kept_selection_colours`](crate::kept::kept_selection_colours)). Neither says
//! anything to the toolkit about the text itself, so its size, its breaks and the
//! places of its letters cannot be others.
//!
//! # Which text it is
//!
//! A text is known in the window by a [`Key`] that the kit makes, where the leaf is
//! rendered ([`Key::of_a_leaf`]): what the nearest named part or item of a list is
//! known by, the way from there to the leaf, and the number of the text in the leaf,
//! as a label has two. An application writes nothing for it. Outside a view there is
//! no key, and such a text is drawn and not selected. What is selected is the window's
//! ([`selecting`]), which asks the texts.
//!
//! An application that is told of a passage has no keys. It knows a text by the name of
//! its leaf ([`passage`]).
//!
//! # A text that is cut
//!
//! Where a text ends in an ellipsis, or begins with one, the letters under it are
//! not there to be pointed at. A passage that reaches the cut has all that is behind
//! it: who selects a shortened line to its end copies the whole.

use crate::forward::InChild;
use crate::kept::kept_selection_colours;
use crate::said::Name;
use crate::surface::Ground;
use crate::view::SearchWords;
use cosmic::iced::advanced::graphics::text::cosmic_text::{Affinity, Buffer, Cursor, LayoutRun};
use cosmic::iced::advanced::renderer::{self, Quad};
use cosmic::iced::advanced::text::Renderer as TextRenderer;
use cosmic::iced::advanced::widget::{Operation, Tree, text::State, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay,
};
use cosmic::iced::{Background, Color, Event, Length, Point, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use selecting::{Answer, Asked, Says, Wants};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

#[path = "reading_passage.rs"]
pub(crate) mod passage;
#[path = "reading_selecting.rs"]
pub(crate) mod selecting;

type Paragraph = <Renderer as TextRenderer>::Paragraph;

/// How much is taken at a time: by a press, a double click, a triple click
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Letter,
    Word,
    Whole,
}

/// What a text says, and how it was drawn. Places are bytes of its source.
pub(crate) trait Reads {
    fn source(&self) -> &str;

    /// The words of `passage`, as they are copied
    fn words(&self, passage: Range<usize>) -> String {
        self.source().get(passage).unwrap_or_default().to_owned()
    }

    /// The passage of this `unit` that the letter after the place `at` is in, or the last
    fn around(&self, at: usize, unit: Unit) -> Range<usize> {
        around(self.source(), at, unit)
    }

    /// The paragraphs that were drawn, in the order of reading, where the text has
    /// the state `tree` in a box of this `size`
    fn blocks<'t>(&self, tree: &'t Tree, size: Size) -> Vec<Block<'t>>;

    /// Draws the letters alone once more, in `colour`, with the text's box at
    /// `bounds` and nothing of them outside `within`. A pixel of the screen is one
    /// part in `scale` of a length
    fn letters(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        bounds: Rectangle,
        scale: f32,
        colour: Color,
        within: Rectangle,
    );

    /// The place in the source of a byte of what was drawn. They are one where the
    /// text is drawn as it is written
    fn in_source(&self, _: &Tree, drawn: usize) -> usize {
        drawn
    }

    /// The other direction of [`in_source`](Self::in_source)
    fn in_drawn(&self, _: &Tree, place: usize) -> usize {
        place
    }
}

/// The passage of this `unit` that the letter after the place `at` of `text` is in, or the
/// last: a word is whose letter it is, and a place between two words is in neither
pub(crate) fn around(text: &str, at: usize, unit: Unit) -> Range<usize> {
    match unit {
        Unit::Letter => at..at,
        Unit::Word => {
            let words = text.split_word_bound_indices();
            let mut words = words.map(|(from, word)| from..from + word.len());
            let last = text.split_word_bound_indices().next_back();
            words
                .find(|word| at < word.end)
                .or(last.map(|(from, word)| from..from + word.len()))
                .unwrap_or(at..at)
        }
        Unit::Whole => 0..text.len(),
    }
}

// --- Where the letters stand ----------------------------------------------------

/// One shaped paragraph of a drawn text
pub(crate) struct Block<'t> {
    pub(crate) buffer: &'t Buffer,
    /// Its top left corner in the text's box
    pub(crate) at: Point,
    /// The byte of the drawn text that it begins with
    pub(crate) from: usize,
}

/// An ellipsis in a line. The shaper puts it at the seam between what is seen and what
/// is not, and gives it no bytes
struct Ellipsis {
    /// What is not seen for it, in bytes of its written line: the line's beginning or
    /// its end
    hides: Range<usize>,
    x: f32,
    width: f32,
}

impl Ellipsis {
    fn of(run: &LayoutRun<'_>) -> Option<Self> {
        let it = run.glyphs.iter().find(|it| it.start == it.end)?;
        let seam = it.start;
        let ends = run.glyphs.iter().any(|it| it.start < seam);
        Some(Self {
            hides: if ends { seam..run.text.len() } else { 0..seam },
            x: it.x,
            width: it.w,
        })
    }

    /// The place that a hit at `at` is meant for: past the seam, the far end of all
    /// that is hidden
    fn beyond(&self, at: usize) -> usize {
        match self.hides.start {
            0 if at <= self.hides.end => 0,
            seam if seam > 0 && at >= seam => self.hides.end,
            _ => at,
        }
    }
}

impl Block<'_> {
    /// The bytes of the drawn text in each of its lines, where a line is what stands
    /// between two breaks that are written in the text
    fn written(&self) -> impl Iterator<Item = Range<usize>> {
        self.buffer.lines.iter().scan(self.from, |from, line| {
            let bytes = *from..*from + line.text().len();
            *from = bytes.end + line.ending().as_str().len();
            Some(bytes)
        })
    }

    /// The lines as they are seen, of the written line of this `number`
    fn seen(&self, number: usize) -> impl Iterator<Item = LayoutRun<'_>> {
        let runs = self.buffer.layout_runs();
        runs.filter(move |run| run.line_i == number)
    }

    /// The byte of the drawn text that is nearest to `point`, in the text's box. For a
    /// word it is where the letter that is there begins, from both halves of that
    fn place(&self, point: Point, unit: Unit) -> usize {
        let hit = self.buffer.hit(point.x - self.at.x, point.y - self.at.y);
        let Some(Cursor {
            line,
            index,
            affinity,
        }) = hit
        else {
            return self.from;
        };
        let Some(bytes) = self.written().nth(line) else {
            return self.from;
        };
        let ellipses = self.seen(line).filter_map(|run| Ellipsis::of(&run));
        let mut at = ellipses.fold(index, |at, ellipsis| ellipsis.beyond(at));
        // The place is after the letter, and none that an ellipsis moved
        if unit == Unit::Word && affinity == Affinity::Before && at == index {
            let text = self.buffer.lines.get(line).map(|line| line.text());
            let before = text.and_then(|text| text.get(..index)).unwrap_or_default();
            let letter = before.grapheme_indices(true).next_back();
            at = letter.map_or(index, |(from, _)| from);
        }
        bytes.start + at
    }

    /// The boxes of `passage`, bytes of the drawn text, a line high, in the text's box
    fn boxes(&self, passage: &Range<usize>) -> Vec<Rectangle> {
        let mut boxes = Vec::new();
        for (number, bytes) in self.written().enumerate() {
            let start = passage.start.max(bytes.start);
            let end = passage.end.min(bytes.end);
            if start >= end {
                continue;
            }
            let (start, end) = (start - bytes.start, end - bytes.start);
            for run in self.seen(number) {
                let letters = run.highlight(
                    Cursor::new_with_affinity(number, start, Affinity::After),
                    Cursor::new_with_affinity(number, end, Affinity::Before),
                );
                // The ellipsis is a letter of what it stands for
                let hidden = Ellipsis::of(&run)
                    .filter(|it| start < it.hides.end && it.hides.start < end)
                    .map(|it| (it.x, it.width));
                boxes.extend(letters.chain(hidden).map(|(x, width)| Rectangle {
                    x: self.at.x + x,
                    y: self.at.y + run.line_top,
                    width,
                    height: run.line_height,
                }));
            }
        }
        boxes
    }

    /// How far a point is below or above its lines
    fn away(&self, y: f32) -> f32 {
        let runs = self.buffer.layout_runs();
        let low = runs.map(|run| run.line_top + run.line_height);
        let low = self.at.y + low.fold(0.0, f32::max);
        (self.at.y - y).max(y - low).max(0.0)
    }
}

/// The place in `text`, drawn in a box of this `size`, that is nearest to `point` in it, as
/// this `unit` is taken from it ([`Reads::around`])
fn place(text: &impl Reads, tree: &Tree, size: Size, point: Point, unit: Unit) -> usize {
    let blocks = text.blocks(tree, size);
    let nearest = blocks
        .iter()
        .min_by(|one, other| one.away(point.y).total_cmp(&other.away(point.y)));
    let drawn = nearest.map_or(0, |block| block.place(point, unit));
    text.in_source(tree, drawn)
}

/// The boxes of `passage` in `text`, drawn in a box of this `size`, from that one's
/// corner. None reaches out of it, where the text is cut
pub(crate) fn lines(
    text: &impl Reads,
    tree: &Tree,
    size: Size,
    passage: &Range<usize>,
) -> Vec<Rectangle> {
    let drawn = text.in_drawn(tree, passage.start)..text.in_drawn(tree, passage.end);
    let blocks = text.blocks(tree, size);
    let boxes = blocks.iter().flat_map(|block| block.boxes(&drawn));
    let bounds = Rectangle::with_size(size);
    boxes.filter_map(|it| it.intersection(&bounds)).collect()
}

// --- The toolkit's text ---------------------------------------------------------

/// A text that the toolkit's own text widget draws as it is written
pub(crate) struct Plain<'a>(Cow<'a, str>);

fn paragraph(tree: &Tree) -> Option<&Paragraph> {
    match &tree.state {
        tree::State::Some(state) => {
            let state = state.downcast_ref::<State<Paragraph>>()?;
            Some(state.paragraph.raw())
        }
        tree::State::None => None,
    }
}

/// Where the text widget draws its paragraph in `bounds`
fn anchored(paragraph: &Paragraph, bounds: Rectangle) -> Point {
    use cosmic::iced::advanced::text::Paragraph as _;
    bounds.anchor(
        paragraph.min_bounds(),
        paragraph.align_x(),
        paragraph.align_y(),
    )
}

impl Reads for Plain<'_> {
    fn source(&self) -> &str {
        &self.0
    }

    fn blocks<'t>(&self, tree: &'t Tree, size: Size) -> Vec<Block<'t>> {
        let block = paragraph(tree).map(|paragraph| Block {
            buffer: paragraph.buffer(),
            at: anchored(paragraph, Rectangle::with_size(size)),
            from: 0,
        });
        block.into_iter().collect()
    }

    fn letters(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        bounds: Rectangle,
        _: f32,
        colour: Color,
        within: Rectangle,
    ) {
        if let Some(paragraph) = paragraph(tree) {
            renderer.fill_paragraph(paragraph, anchored(paragraph, bounds), colour, within);
        }
    }
}

/// `text`, which reads `content`, as a text that is read
pub(crate) fn read<'a, Message: 'a>(
    text: widget::Text<'a, Theme, Renderer>,
    content: impl Into<Cow<'a, str>>,
) -> Element<'a, Message> {
    read_as(text, Plain(content.into()), Vec::new())
}

/// [`read`], with `words` marked in it
pub(crate) fn read_marking<'a, Message: 'a>(
    text: widget::Text<'a, Theme, Renderer>,
    content: impl Into<Cow<'a, str>>,
    words: &SearchWords,
) -> Element<'a, Message> {
    let content = content.into();
    let marks = words.places_in(&content);
    read_as(text, Plain(content), marks)
}

/// What `drawn` draws, which reads as `text`, with `marks` behind its letters
pub(crate) fn read_as<'a, Message: 'a>(
    drawn: impl Into<Element<'a, Message>>,
    text: impl Reads + 'a,
    marks: Vec<Range<usize>>,
) -> Element<'a, Message> {
    Element::new(Read {
        content: drawn.into(),
        text,
        marks,
        key: Key::next(),
        ground: Ground::here(),
    })
}

// --- Which text it is -----------------------------------------------------------

/// What a text is known by in its window (the module's documentation)
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    known: Arc<str>,
    /// What an application knows it by ([`passage::Passage`])
    name: Option<Name>,
}

/// The leaf that is being built, and how many texts of it there are so far
struct Leaf {
    known: String,
    name: Option<Name>,
    texts: Cell<usize>,
}

thread_local! {
    static LEAF: RefCell<Option<Leaf>> = const { RefCell::new(None) };
}

impl Key {
    /// It begins with what the nearest named part or item of a list is known by
    pub(crate) fn as_str(&self) -> &str {
        &self.known
    }

    /// The name path of what it stands in, in its view
    fn holder(&self) -> &str {
        let (round, _) = self.known.rsplit_once('[').unwrap_or_default();
        round.split_once('/').unwrap_or_default().1
    }

    /// The name of its leaf, where that has one and this is the leaf's first text
    pub(crate) fn name(&self) -> Option<&Name> {
        self.name.as_ref()
    }

    /// What is built while the answer lives are the texts of the leaf that stands so
    /// many `steps` below what is known by `round`, and has this `name` itself
    pub(crate) fn of_a_leaf(round: &str, steps: &[usize], name: Option<Name>) -> impl Drop {
        struct Held(Option<Leaf>);
        impl Drop for Held {
            fn drop(&mut self) {
                let before = self.0.take();
                let built = LEAF.with(|leaf| leaf.replace(before));
                drop(built);
            }
        }
        let leaf = Leaf {
            known: format!("{round}{steps:?}"),
            name,
            texts: Cell::new(0),
        };
        Held(LEAF.with(|held| held.replace(Some(leaf))))
    }

    /// The next text's of the leaf that is being built. None outside a view
    fn next() -> Option<Self> {
        LEAF.with_borrow(|leaf| {
            let leaf = leaf.as_ref()?;
            let number = leaf.texts.get();
            leaf.texts.set(number + 1);
            Some(Self {
                known: format!("{}:{number}", leaf.known).into(),
                name: leaf.name.clone().filter(|_| number == 0),
            })
        })
    }
}

// --- The widget -----------------------------------------------------------------

/// How strong a mark is over what is behind the text: the design library's
/// highlight (`colouring/highlight`), of the accent.
const MARK: f32 = 0.32;

/// A text that is read (the module's documentation). It is the widget that draws
/// it in every other way.
struct Read<'a, Message, T> {
    content: Element<'a, Message>,
    text: T,
    /// The passages that are marked
    marks: Vec<Range<usize>>,
    key: Option<Key>,
    ground: Ground,
}

fn fill(renderer: &mut Renderer, bounds: Rectangle, colour: Color) {
    let quad = Quad {
        bounds,
        snap: true,
        ..Quad::default()
    };
    renderer.fill_quad(quad, Background::Color(colour));
}

impl<Message, T: Reads> Read<'_, Message, T> {
    /// What there is of `passage`, from letter to letter. An application can have kept one
    /// of another text than this
    fn within(&self, passage: Range<usize>) -> Range<usize> {
        let source = self.text.source();
        let is_one = |at: &usize| source.is_char_boundary(*at);
        let end = source.len();
        let from = (0..=passage.start.min(end)).rev().find(is_one);
        let to = (passage.end.min(end)..=end).find(is_one);
        from.unwrap_or(0)..to.unwrap_or(end)
    }

    /// What the text, which has the state `tree` and is at `bounds`, answers
    fn says(&self, tree: &Tree, bounds: Rectangle, wants: Wants) -> Says {
        let source = self.text.source();
        let end = source.len();
        let near = |point: Point, unit| {
            let point = Point::ORIGIN + (point - bounds.position());
            let place = place(&self.text, tree, bounds.size(), point, unit);
            (point, self.text.around(place, unit))
        };
        let passage = match wants {
            Wants::Place(point, unit) => {
                let (point, passage) = near(point, unit);
                let letters = lines(&self.text, tree, bounds.size(), &(0..end));
                return Says::Place {
                    passage,
                    on_letters: letters.iter().any(|line| line.contains(point)),
                };
            }
            Wants::Words(passage) => passage,
            Wants::AsFarAs(point, unit, from) => {
                let (_, passage) = near(point, unit);
                from.start.min(passage.start)..from.end.min(end).max(passage.end)
            }
            Wants::Lines(passage) => {
                let lines = lines(&self.text, tree, bounds.size(), &self.within(passage));
                let corner = Vector::new(bounds.x, bounds.y);
                return Says::Lines(lines.into_iter().map(|line| line + corner).collect());
            }
        };
        let passage = passage.start.min(end)..passage.end.min(end);
        Says::Words {
            words: self.text.words(passage.clone()),
            until: source.get(..passage.end).unwrap_or_default().into(),
            passage,
        }
    }
}

impl<'a, Message: 'a, T: Reads> Widget<Message, Theme, Renderer> for Read<'a, Message, T> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, update, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let content = self.content.as_widget_mut();
        content.operate_in(&mut tree.children, layout, renderer, operation);
        let (Some(key), Some(text)) = (&self.key, tree.children.first()) else {
            return;
        };
        let bounds = layout.bounds();
        let mut asked = Asked {
            key: key.clone(),
            wants: None,
        };
        operation.custom(None, bounds, &mut asked);
        if let Some(wants) = asked.wants {
            let mut answer = Answer(Some(self.says(text, bounds, wants)));
            operation.custom(None, bounds, &mut answer);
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
        let bounds = layout.bounds();
        let corner = Vector::new(bounds.x, bounds.y);
        let text = tree.children.first();
        if let (false, Some(text)) = (self.marks.is_empty(), text) {
            let mut colour = Color::from(theme.cosmic().accent_color());
            colour.a = MARK;
            for mark in &self.marks {
                for line in lines(&self.text, text, bounds.size(), mark) {
                    fill(renderer, line + corner, colour);
                }
            }
        }
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let key = self.key.as_ref();
        let passage = key.and_then(|key| crate::window::reading(|it| it.in_text(key)).flatten());
        if let (Some(passage), Some(text)) = (passage, text) {
            let ground = self.ground.colour(theme);
            let (tint, letters) = kept_selection_colours(theme, style.text_color, ground);
            for line in lines(&self.text, text, bounds.size(), &passage) {
                let Some(line) = (line + corner).intersection(viewport) else {
                    continue;
                };
                // A layer's fills are under all of its letters, so this is one of its own
                renderer.with_layer(line, |renderer| {
                    fill(renderer, line, tint);
                    let scale = style.scale_factor as f32;
                    (self.text).letters(text, renderer, bounds, scale, letters, line);
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
