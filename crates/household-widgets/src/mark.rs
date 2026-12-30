// SPDX-License-Identifier: GPL-3.0-only

//! What an icon marks ([`Mark`]), and the drawing of it: beside the icon, or cut
//! into it.
//!
//! The drawings are the design library's (household-ui, ICONS.md, "Marks"), on
//! the 16 by 16 canvas of an icon: a dot or a triangle at the top right, a digit
//! or a plus at the bottom right. They differ by shape and never by colour, and
//! are in the icon's own.
//!
//! **Cut in.** A mark that is laid over an icon runs together with its strokes.
//! So the icon has a hole where the mark is, larger than the mark (by 2, and over
//! a digit by 1), and the mark stands in the hole. This is one rule for every icon, and an icon
//! looks the same with a mark as without one everywhere else.
//!
//! [`cut_into`] makes one new picture of the icon and its mark. The icon is whole
//! inside it, as a picture that a mask leaves the hole in, so nothing is read or
//! changed in the application's drawing: whatever the renderer draws of it alone
//! it draws there. The toolkit draws a symbolic icon in one colour, and that is
//! the colour the mark is to have, so one picture is enough.
//!
//! It is made once for each icon and mark, and kept. No file is read: the icon has
//! to be there as bytes, as an application's own are. One that is known by its
//! path alone has its mark beside it, and so has a picture that is not a symbolic
//! SVG, whose colours would be lost, and one that has another picture in it (an
//! `<image>`), which the renderer leaves out of an SVG that is in an SVG.

use cosmic::iced::advanced::svg;
use cosmic::widget::icon;
use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU32;

/// What an icon marks, beside what it is the icon of. Nothing marked is nothing
/// to say: a thing that runs, or rests, has no mark.
///
/// **It is given its words, in the application's language**, as everything in the
/// kit is: they are in the tip and are read out, after the words of the icon. A
/// count's words have the number in them and say what is counted: "3 running",
/// "2 new messages".
///
/// ```
/// use household_widgets::view::Mark;
/// use std::num::NonZeroU32;
///
/// // A count of nought is no mark
/// fn unread(messages: u32) -> Option<Mark> {
///     let count = NonZeroU32::new(messages)?;
///     Some(Mark::count(count, format!("{count} unread")))
/// }
/// assert_eq!(unread(0), None);
/// ```
///
/// It cannot be written:
///
/// ```compile_fail,E0308
/// household_widgets::view::Mark::count(0, "0 unread");
/// ```
///
/// And no count is without its words:
///
/// ```compile_fail,E0061
/// household_widgets::view::Mark::count(std::num::NonZeroU32::MIN);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mark {
    sign: Sign,
    words: String,
}

impl Mark {
    /// It finished, and has not been looked at: a dot. `words` say so: "finished".
    pub fn finished(words: impl Into<String>) -> Self {
        Self::new(Sign::Finished, words)
    }

    /// It waits for the person: a triangle. `words` say for what: "needs an answer".
    pub fn waiting(words: impl Into<String>) -> Self {
        Self::new(Sign::Waiting, words)
    }

    /// So many of them. An icon has a digit cut into it up to nine and a plus
    /// above; beside it stands the number. `words` say how many of what:
    /// "3 running".
    pub fn count(count: NonZeroU32, words: impl Into<String>) -> Self {
        Self::new(Sign::Count(count), words)
    }

    fn new(sign: Sign, words: impl Into<String>) -> Self {
        let words = words.into();
        Self { sign, words }
    }

    /// What is drawn of it
    pub(crate) fn sign(&self) -> Sign {
        self.sign
    }

    /// What it says, for a tip and for assistive technology
    pub(crate) fn words(&self) -> &str {
        &self.words
    }
}

/// What is drawn of a mark
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Sign {
    Finished,
    Waiting,
    Count(NonZeroU32),
}

impl Sign {
    /// The shape it is drawn as.
    fn shape(self) -> Shape {
        match self {
            Self::Finished => Shape::Dot,
            Self::Waiting => Shape::Triangle,
            Self::Count(count) => match count.get() {
                1 => Shape::Strokes("M14 8V16M11 10H14"),
                2 => Shape::Strokes("M10 9H15V12H11V15H16"),
                3 => Shape::Strokes("M10 9H15V15H10M11 12H15"),
                4 => Shape::Strokes("M11 8V12H15M15 8V16"),
                5 => Shape::Strokes("M16 9H11V12H15V15H10"),
                6 => Shape::Strokes("M16 9H11V15H15V12H12"),
                7 => Shape::Strokes("M10 9H15V16"),
                8 => Shape::Strokes("M11 9H15V15H11ZM11 12H15"),
                9 => Shape::Strokes("M10 15H15V9H11V12H15"),
                _ => Shape::Strokes("M10 12H16M13 9V15"),
            },
        }
    }

    /// The mark alone, to stand beside an icon: [`WIDTH`] wide on the icon's
    /// canvas and as high as the icon, so that it is where it would be cut in.
    pub(crate) fn alone(self) -> icon::Handle {
        let (mark, left) = (self.shape().drawn(), CANVAS - WIDTH);
        symbolic(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{CANVAS}" viewBox="{left} 0 {WIDTH} {CANVAS}">{mark}</svg>"#
        ))
    }
}

/// The side of an icon's canvas, which the marks are drawn on
const CANVAS: u16 = 16;
/// More than the width of any icon that is as high as the canvas
const WIDEST: u16 = 40 * CANVAS;
/// The width of every mark on it
const WIDTH: u16 = 6;

/// How wide a mark is beside an icon `size` large
pub(crate) fn width_beside(size: u16) -> f32 {
    f32::from(size) * f32::from(WIDTH) / f32::from(CANVAS)
}

/// The shapes of the marks
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Dot,
    Triangle,
    /// A digit or the plus: strokes 2 wide along this path
    Strokes(&'static str),
}

impl Shape {
    /// The shape, in SVG
    fn drawn(self) -> String {
        match self {
            Self::Dot => r#"<circle cx="13" cy="3" r="3"/>"#.to_owned(),
            Self::Triangle => triangle("#000", 0.6),
            Self::Strokes(path) => {
                format!(r##"<path d="{path}" fill="none" stroke="#000" stroke-width="2"/>"##)
            }
        }
    }

    /// The hole for it, in SVG: the shape and 2 more all round; for a digit one
    /// box, the same for each, that runs off the canvas
    fn hole(self) -> String {
        match self {
            Self::Dot => r#"<circle cx="13" cy="3" r="5"/>"#.to_owned(),
            Self::Triangle => triangle("#000", 4.6),
            Self::Strokes(_) => r#"<rect x="8" y="7" width="10" height="11" rx="2"/>"#.to_owned(),
        }
    }
}

/// The triangle in `colour`, its corners rounded by a line `line` wide
fn triangle(colour: &str, line: f32) -> String {
    format!(
        r#"<polygon points="13,0.4 16,5.7 10,5.7" fill="{colour}" stroke="{colour}" stroke-width="{line}" stroke-linejoin="round"/>"#
    )
}

/// `icon` with `sign` cut into it, or none where it cannot be: it is no symbolic
/// SVG, or has a picture in it, or its bytes are not here (the module's
/// documentation).
pub(crate) fn cut_into(icon: &icon::Handle, sign: Sign) -> Option<icon::Handle> {
    let icon::Data::Svg(picture) = &icon.data else {
        return None;
    };
    let svg::Data::Bytes(bytes) = picture.data() else {
        return None;
    };
    if !icon.symbolic {
        return None;
    }
    let shape = sign.shape();
    let key = (picture.id(), shape);
    let make = || {
        let has_a_picture = bytes.windows(6).any(|tag| tag == b"<image");
        (!has_a_picture).then(|| symbolic(with_a_hole(bytes, shape)))
    };
    let kept = CUT.try_with(|kept| {
        let mut kept = kept.try_borrow_mut().ok()?;
        if kept.len() >= KEPT {
            kept.clear();
        }
        Some(kept.entry(key).or_insert_with(make).clone())
    });
    // A thread that is ending keeps nothing
    kept.ok().flatten().unwrap_or_else(make)
}

/// How many marked icons a thread keeps before it starts again: more than an
/// application has in sight
const KEPT: usize = 512;

thread_local! {
    /// The marked icons made so far, by the icon and the shape of its mark, or none
    /// where it cannot be cut
    static CUT: RefCell<HashMap<(u64, Shape), Option<icon::Handle>>> = RefCell::default();
}

/// The picture of the SVG in `icon` with `shape` in a hole in it.
///
/// An icon may be drawn on another canvas than ours, as some of COSMIC's are, a
/// pixel wider. The renderer makes such an icon as high as its box and has it begin
/// at the left, and what is wider than the box is not seen. It is the same here
/// (the icon has all the width it may want, and the canvas ends it), so that it does
/// not move as it is marked.
fn with_a_hole(icon: &[u8], shape: Shape) -> String {
    let data: String = icon.iter().map(|byte| format!("%{byte:02X}")).collect();
    let (hole, mark) = (shape.hole(), shape.drawn());
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{CANVAS}" height="{CANVAS}" viewBox="0 0 {CANVAS} {CANVAS}"><mask id="hole" maskUnits="userSpaceOnUse" x="0" y="0" width="{CANVAS}" height="{CANVAS}"><rect width="{CANVAS}" height="{CANVAS}" fill="#fff"/>{hole}</mask><g mask="url(#hole)"><image width="{WIDEST}" height="{CANVAS}" preserveAspectRatio="xMinYMin" href="data:image/svg+xml,{data}"/></g>{mark}</svg>"##
    )
}

/// `svg` as a symbolic icon
fn symbolic(svg: String) -> icon::Handle {
    icon::from_svg_bytes(svg.into_bytes()).symbolic(true)
}

#[cfg(test)]
#[path = "mark_tests.rs"]
mod tests;
