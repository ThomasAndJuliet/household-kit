// SPDX-License-Identifier: GPL-3.0-only

//! A frame: a fixed padding round one part, drawn by the host's chrome,
//! planned from the part's own plan.
//!
//! A frame may also say a least height (`Child::frame_at_least`): a height
//! it is never lower than, whatever its content needs. It is then as high
//! as the larger of its content with the padding and that least height,
//! and where the least height is the larger it holds its content in the
//! middle of the height that is left between the padding's top and bottom.
//! That is all a least height changes. A frame is hidden where its content
//! is, is no size where its content is no size, and plans its content
//! across the width the padding leaves, with a least height as without
//! one: so a holder that sets a least height on some of its frames (a row
//! of a list of settings is at least as high as a control and its space)
//! treats an empty one, a broken one and a centred one as it treats every
//! other frame.

use crate::allocation::fits;
use crate::part::Child;
use crate::plan::{Failure, Placed, Plan, too_high, too_wide};
use crate::{Host, Level, Measured, Point, Sides, Size, validate_measurement};

/// Space round a part's four edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Padding {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Padding {
    /// The padding across: left and right.
    pub fn x(self) -> f32 {
        self.left + self.right
    }

    /// The room that the padding is beside what it is round, which that may
    /// hang over (`crate::overhang`).
    pub(crate) fn sides(self) -> Sides {
        Sides {
            start: self.left,
            end: self.right,
        }
        .lengths()
    }

    /// The padding down: top and bottom.
    pub fn y(self) -> f32 {
        self.top + self.bottom
    }
}

/// A fixed padding round one child (`Child::frame`), a height the whole is
/// never lower than (`Child::frame_at_least`), and what the host draws in
/// it.
pub struct Frame<'a, H: Host> {
    pub(crate) content: Child<'a, H>,
    pub(crate) padding: Padding,
    /// The least height of the frame, padding included; zero for a frame
    /// that says none, which no height is below.
    pub(crate) least_height: f32,
    pub(crate) chrome: H::Chrome,
}

impl<'a, H: Host> Frame<'a, H> {
    /// The child the frame holds.
    pub fn content(&self) -> &Child<'a, H> {
        &self.content
    }

    /// The padding round the content.
    pub fn padding(&self) -> Padding {
        self.padding
    }

    /// The height the frame is never lower than, its padding included
    /// (`Child::frame_at_least`); zero for a frame that says none.
    pub fn least_height(&self) -> f32 {
        self.least_height
    }

    /// What the host draws the padding with.
    pub fn chrome(&self) -> &H::Chrome {
        &self.chrome
    }

    /// The room beside the content, where the frame can use `room` beside itself
    /// (`crate::overhang`): the padding and that.
    ///
    /// The bar of a scroller that the frame holds stands in the frame's own
    /// padding where it has any at the end, and goes no further out than the frame
    /// does: there the room is that of the frame's box.
    pub(crate) fn room_inside(&self, level: Level, room: Sides) -> Sides {
        let padding = self.padding.sides();
        let reach = self.content.reach(level).past(padding).sides();
        let end = if padding.end > 0.0 {
            room.end.min(reach.end)
        } else {
            room.end
        };
        padding.and(Sides { end, ..room })
    }

    /// The content's measurement with the padding added round it, and no
    /// lower than the frame's least height. The frame's minimum width adds
    /// the padding to the width the content cannot go below
    /// (`WidthCapacity::least`): for content of weight zero, its preferred
    /// width, not its minimum. Both heights, the one the frame prefers and
    /// the one it cannot go below, are the content's with the padding, or
    /// the least height where that is more.
    ///
    /// A content whose own measurement is no valid size
    /// (`validate_measurement`) makes the frame no size
    /// (`Measured::INVALID`), as it does a scroller (`Scroller::measure`):
    /// so whoever plans the frame refuses it, and a frame is never planned
    /// round a content that a row, a column or a wrap would refuse. The
    /// whole measurement is checked and not the numbers the frame reads,
    /// since of a content of weight zero it never reads the least width.
    /// The check comes before the least height, so that a least height
    /// does not make a height out of a content that has none.
    ///
    /// The content may hang over the padding, and after that over the `room`
    /// beside the frame (`room_inside`).
    pub(crate) fn measure(&self, level: Level, context: &H::Context, room: Sides) -> Measured {
        let room = self.room_inside(level, room);
        let inner = self.content.measured_in(level, context, room);
        if validate_measurement(inner).is_err() {
            return Measured::INVALID;
        }
        let chrome = Size::new(self.padding.x(), self.padding.y());
        Measured {
            preferred: Size::new(
                inner.preferred.width + chrome.width,
                (inner.preferred.height + chrome.height).max(self.least_height),
            ),
            minimum: Size::new(
                self.content.width_capacity(inner).least() + chrome.width,
                (inner.minimum.height + chrome.height).max(self.least_height),
            ),
        }
    }

    /// The frame's plan in `width` with unbounded height
    /// (`Child::plan_across`): its content across what the padding leaves
    /// of the width. `grows` is whether the frame was told to grow
    /// (`Child::grow`), which is said on the frame's child and not kept
    /// here.
    ///
    /// **The content** is planned in what the padding leaves as the one
    /// part of any holder is, which is how a stage of an own root and the
    /// content of a scroller are planned (`Child::root_across_alone`,
    /// through `Child::frame_content_across`, which asks the content
    /// nothing where the answer would change nothing). A part with
    /// something to set out in the width has all of it: a row, a column,
    /// an own root. Any other takes what its capacity, its growth and its
    /// cap give it, so a part that does not grow keeps its width in a
    /// frame that has more, as it does in a column. A centred part
    /// (`Child::centre_width`) stands in the middle of what it leaves, and
    /// every other where the padding ends.
    ///
    /// **The frame's width.** A frame that grows is as wide as the width
    /// it is given, which is what the padding leaves of it and the
    /// padding: growing is taking that width, and the frame's box is what
    /// took it, whatever the frame holds. So the part after it in a
    /// row stands after the frame's box, and what paints the frame paints
    /// that box from side to side. A frame that does not grow is as wide
    /// as what its content spans, with the padding: the content's own
    /// width, or all of what the padding leaves where the content was
    /// moved to the middle of it. In unbounded width there is no width to
    /// take, and a frame that grows is as wide as one that does not.
    ///
    /// What the padding leaves is the room less the padding, and the
    /// frame's size is its content's plus the padding: the arithmetic of
    /// the toolkit that lays a frame out, so that the plan is the numbers
    /// the toolkit finds. The difference is rounded, and can leave the
    /// content a rounding step less than it needs in a frame that has the
    /// room it asked for; the tolerance of the content's own fit allows
    /// that step while the step is within it (`allocation`, "How a fit is
    /// decided").
    ///
    /// The frame hangs over by `over` in the `room` beside it, where its content
    /// does past the padding (`crate::overhang`): its box is wider by that.
    ///
    /// A room narrower than the padding is the frame's own failure; a
    /// failure planning the content comes up with the content's step, 0, in
    /// front (`Failure`).
    pub(crate) fn plan_across(
        &self,
        level: Level,
        context: &H::Context,
        grows: bool,
        width: f32,
        over: Sides,
        room: Sides,
    ) -> Result<Plan, Failure> {
        let horizontal = self.padding.x();
        if !fits(horizontal, width) {
            return Err(too_wide(horizontal, width));
        }
        let inner = (width - horizontal).max(0.0);
        let content = self
            .content
            .frame_content_across(level, context, inner, self.room_inside(level, room))
            .map_err(|failure| failure.in_child(0))?;
        let spanned = content.span + horizontal;
        let across = if grows && width.is_finite() {
            // What the padding leaves and the padding, as the toolkit
            // adds them up, and never narrower than what the frame holds:
            // a part that is wider than the frame was given is the part's
            // to answer for.
            spanned.max(inner + horizontal)
        } else {
            spanned
        };
        let mut result = Plan::leaf(Size::new(across + over.x(), 0.0));
        result.children.push(Placed {
            index: 0,
            position: Point::new(
                content.box_from(over.start + self.padding.left),
                self.padding.top,
            ),
            plan: content.plan,
        });
        Ok(self.as_high_as_its_content(result))
    }

    /// The frame's plan in `height`, from `across`, its plan in the same
    /// width with unbounded height (`Child::plan_along`): its content along
    /// what the padding leaves of the height, by the same arithmetic as
    /// across. `grow_height` is the growth in height in effect for the
    /// frame, which its content inherits (`Child::grow_height_in_effect`):
    /// the frame takes none of it itself, and is as high as its content
    /// comes out and its padding, or as its least height where that is
    /// more, whatever height it is given.
    ///
    /// A room lower than what the frame needs with nothing in it, the
    /// padding or the least height where that is more, is the frame's own
    /// failure. The content is planned along what the padding leaves of
    /// the height, with a least height as without one: the least height
    /// takes no room from the content, since the frame is never lower than
    /// the content and the padding together.
    pub(crate) fn plan_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        grow_height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        let vertical = self.padding.y();
        let own = vertical.max(self.least_height);
        if !fits(own, height) {
            return Err(too_high(own, height));
        }
        // A plan with no placement is not a frame's: invalid input.
        let Placed {
            index,
            position,
            plan,
        } = across.children.pop().ok_or_else(Failure::invalid)?;
        let plan = self
            .content
            .plan_along(
                level,
                context,
                (height - vertical).max(0.0),
                grow_height,
                plan,
            )
            .map_err(|failure| failure.in_child(0))?;
        across.children.push(Placed {
            index,
            position,
            plan,
        });
        Ok(self.as_high_as_its_content(across))
    }

    /// `plan`, the frame's with its content placed, with the height and the
    /// floor of height the content's give it: each with the padding added,
    /// and neither below the frame's least height.
    ///
    /// Where the least height is more than the content and the padding,
    /// the content stands in the middle of the height that is left: half
    /// of it above the content and half below, inside the padding. The
    /// half is not rounded, as the half a row leaves above a part that is
    /// lower than its line is not (`arrange`). Where the content and the
    /// padding reach the least height nothing is left, and the content is
    /// right below the padding's top, as in a frame that says no least
    /// height. The place is set again each time the frame is planned,
    /// across and along, from the height the content has then.
    fn as_high_as_its_content(&self, mut plan: Plan) -> Plan {
        let vertical = self.padding.y();
        if let Some(content) = plan.children.first_mut() {
            let needed = content.plan.size.height + vertical;
            let height = needed.max(self.least_height);
            content.position.y = self.padding.top + (height - needed) / 2.0;
            plan.size.height = height;
            plan.minimum_height = (content.plan.minimum_height + vertical).max(self.least_height);
        }
        plan
    }
}
