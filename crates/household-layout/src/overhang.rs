// SPDX-License-Identifier: GPL-3.0-only

//! What of a part's box is not seen, and stands over the room beside it.
//!
//! A button that is a word alone has a box round the word, which takes the press
//! and is washed under the pointer, and which nobody sees otherwise. Such a part
//! says how far its box reaches past what is seen, at its start and at its end
//! (`Child::seen_within`), and is placed by what is seen: its word stands where
//! the text above it does, and the rest of its box hangs over the room at that
//! side.
//!
//! **A length is of what is seen; a box is the whole.** A part that hangs over by
//! 16 at each side and is 100 wide takes 68 of its holder's width. That is what
//! it measures to its holder (`Child::measured_in`), what the holder shares out
//! and what it adds up. The plan's size is the box, 100
//! ([`Plan::size`](crate::Plan::size)), and the plan records what of it hangs
//! over ([`Plan::over`](crate::Plan::over)); the holder places the box that much
//! further out. A row, a column and what else is made of parts has a box round
//! those of its parts, so what hangs over in it hangs over it in turn, and a
//! part is always inside the box of its holder.
//!
//! **How far a part would reach** is read from the parts (`Child::reach`):
//!
//! | Part | At its start | At its end |
//! |---|---|---|
//! | A leaf | what it says | the same |
//! | A row | its first visible part's | its last visible part's |
//! | A column, a wrap, an own root | the most of any part's | the same |
//! | Forms, a scroller down | what it shows | the same |
//! | A frame | what its content reaches past the padding | the same |
//! | A strip, a part whose edge is seen ([`Edge::Seen`]) | nothing | nothing |
//!
//! A leaf that grows is a wider box round the same word, which stands at its
//! start: it is in line there, and at its end the box has room in it that
//! nothing is drawn in.
//!
//! **How far it may** is the room beside it, handed down as the width is. At a
//! root there is none. A frame gives what it holds the padding at that side, and
//! what it hangs over by itself: it is nothing but room until something is painted
//! in it, and whoever makes it says whether anything is ([`Edge`]). A
//! column, a wrap, an own root and a row's ends give what they were given. A part
//! hangs over by the smaller of the two, and what is left of its reach stays in
//! its holder: what is seen moves in by that, and no box passes an edge.
//!
//! **A bar** stands at the end of a scroller down, in the room beside it
//! (`Host::BAR_BESIDE`). The scroller gives what it holds the room less the
//! bar's. Where the room is narrower than the bar, what it gives is less than
//! nothing: the bar lies over the end of what is scrolled for the rest, and the
//! first padding there gives that much less. So no box is under a bar, whether
//! the padding is outside the scroller or in it, and also where it is that of a
//! card whose edge is seen.
//!
//! **Between two parts of a row or of a wrap** the gap is the kind's, or what the
//! two ask of it where that is more. A part asks for what it reaches. So two
//! boxes may touch and never overlap, whatever each of them is, and each part has
//! there all it would reach. A scroller down asks for nothing, since
//! what it shows changes as it scrolls, and the part beside it would move: what
//! it holds has what the other leaves of the gap, and its bar stands there. Two
//! scrollers beside one another have half of it each.
//!
//! What a column reaches is the most of its parts, so a part that comes into a
//! column, or is hidden, can change a gap beside the column that is smaller than
//! what a control reaches. Where nothing is to move, that gap is as wide as the
//! widest reach.
//!
//! A tree in which nothing says how far it reaches is planned as if none of this
//! were here: how far a part reaches is worked out where the part is made
//! (`Child::reaches`), and where nothing in it reaches anywhere, nothing is
//! asked.

/// Whether the edge of a part's box is seen, which whoever makes a frame says
/// (`Child::frame`): nothing hangs over an edge that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// Something is painted in the box: a fill, a border.
    Seen,
    /// Nothing is: the box is room and no more.
    NotSeen,
}

/// How a part stands to the room at one side of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Side {
    /// How far its box would reach past what is seen of it.
    pub(crate) reach: f32,
    /// How much of that it asks of the gap to what is beside it in a row.
    pub(crate) asks: f32,
    /// Whether it has what is left of such a gap: it scrolls.
    pub(crate) has_the_rest: bool,
}

impl Side {
    fn most(self, other: Self) -> Self {
        Self {
            reach: self.reach.max(other.reach),
            asks: self.asks.max(other.asks),
            has_the_rest: self.has_the_rest || other.has_the_rest,
        }
    }

    fn past(self, padding: f32) -> Self {
        Self {
            reach: (self.reach - padding).max(0.0),
            asks: (self.asks - padding).max(0.0),
            ..self
        }
    }

    /// How much of the `room` at this side the part and what is in it can use:
    /// no more than it reaches, unless a bar stands there.
    fn used(self, room: f32) -> f32 {
        if self.has_the_rest {
            room
        } else {
            room.min(self.reach)
        }
    }
}

/// How a part stands to the room at its two sides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Reach {
    pub(crate) start: Side,
    pub(crate) end: Side,
}

impl Reach {
    /// A leaf's, which asks for all it reaches.
    pub(crate) fn of(insets: Sides) -> Self {
        let side = |reach| Side {
            reach,
            asks: reach,
            has_the_rest: false,
        };
        Self {
            start: side(insets.start),
            end: side(insets.end),
        }
    }

    /// The larger at each side.
    pub(crate) fn most(self, other: Self) -> Self {
        Self {
            start: self.start.most(other.start),
            end: self.end.most(other.end),
        }
    }

    /// What these are more than `padding` at each side.
    pub(crate) fn past(self, padding: Sides) -> Self {
        Self {
            start: self.start.past(padding.start),
            end: self.end.past(padding.end),
        }
    }

    /// A scroller's down that shows a part that reaches so far.
    pub(crate) fn scrolled(self) -> Self {
        let side = |side: Side| Side {
            asks: 0.0,
            has_the_rest: true,
            ..side
        };
        Self {
            start: side(self.start),
            end: side(self.end),
        }
    }

    /// How far the box would reach.
    pub(crate) fn sides(self) -> Sides {
        Sides {
            start: self.start.reach,
            end: self.end.reach,
        }
    }

    /// How much of the `room` beside the part it and what is in it can use.
    pub(crate) fn used(self, room: Sides) -> Sides {
        Sides {
            start: self.start.used(room.start),
            end: self.end.used(room.end),
        }
    }
}

/// The gap between two parts of a row whose sides at it are these: its own
/// `spacing`, or what the two ask for where that is more.
pub(crate) fn gap(spacing: f32, before: Side, after: Side) -> f32 {
    let asked = before.asks + after.asks;
    if asked > spacing { asked } else { spacing }
}

/// The room that each of the two has in that gap: what it asks for, and one that
/// scrolls what is left.
pub(crate) fn room_in_the_gap(spacing: f32, before: Side, after: Side) -> (f32, f32) {
    let left = (spacing - before.asks - after.asks).max(0.0);
    let (first, second) = match (before.has_the_rest, after.has_the_rest) {
        (true, true) => (left / 2.0, left / 2.0),
        (true, false) => (left, 0.0),
        (false, true) => (0.0, left),
        (false, false) => (0.0, 0.0),
    };
    (before.asks + first, after.asks + second)
}

/// A length at each side of a part: at its start and at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub start: f32,
    pub end: f32,
}

impl Sides {
    /// Nothing at either side.
    pub const NONE: Self = Self {
        start: 0.0,
        end: 0.0,
    };

    /// So much at each side.
    pub const fn both(length: f32) -> Self {
        Self {
            start: length,
            end: length,
        }
    }

    /// The two together.
    pub fn x(self) -> f32 {
        self.start + self.end
    }

    /// Whether there is nothing at either side.
    pub fn is_none(self) -> bool {
        self == Self::NONE
    }

    /// The smaller at each side.
    pub(crate) fn least(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.min(other.end),
        }
    }

    /// What of these there is `room` for: nothing at a side where that is
    /// less than nothing.
    pub(crate) fn within(self, room: Self) -> Self {
        self.least(room).most(Self::NONE)
    }

    /// The larger at each side.
    pub(crate) fn most(self, other: Self) -> Self {
        Self {
            start: self.start.max(other.start),
            end: self.end.max(other.end),
        }
    }

    /// The two at each side, one after the other.
    pub(crate) fn and(self, further: Self) -> Self {
        Self {
            start: self.start + further.start,
            end: self.end + further.end,
        }
    }

    /// These, with nothing at a side whose length is none.
    pub(crate) fn lengths(self) -> Self {
        let length = |side: f32| {
            if crate::part::is_amount(side) {
                side
            } else {
                0.0
            }
        };
        Self {
            start: length(self.start),
            end: length(self.end),
        }
    }
}
