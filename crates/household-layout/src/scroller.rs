// SPDX-License-Identifier: GPL-3.0-only

//! A scroller: one part shown in a box that may be shorter than the part
//! along one way, in which the part scrolls.
//!
//! "Along" here means the way it scrolls, height for [`Way::Down`] and
//! width for [`Way::Sideways`], and "across" the other. Nothing but its way
//! tells a scroller down from a strip.
//!
//! **Across its way a scroller is as its content**: it prefers what its
//! content prefers and can be as small as its content can. **Along its
//! way its length comes from its two ends and the room** ([`Ranges`]): it
//! is never shorter than `from`; where it does not grow along its way it
//! is as long as its content, up to `up_to` and up to the room; where it
//! grows it starts from `from` and takes the room it is given. That is
//! one rule for both ways and for every step of measuring and planning,
//! and the rule a leaf that takes a range of heights has for its height
//! (`ranged_length`).
//!
//! **Its content is planned once, as a root.** A scroller down plans its
//! content in the width it is given and unbounded height, since the
//! content may be as high as it likes; a strip plans its content in
//! unbounded width, and then along the height the strip is given. The
//! box's length along the way is settled afterwards from numbers the plan
//! already has, so whatever its holders do with the height (a column in a
//! column, each sharing its own), the content is not planned again.
//! Measuring plans nothing.
//!
//! **A strip is as high as its content comes out** in the height the strip
//! is given, and higher by the room of its bar where it scrolls (`Host::BAR`).
//! Whether it scrolls follows from its width alone, which is settled first, so
//! its height follows from its width as a wrapped text's does, and nothing is
//! planned again for it. A content that takes the height it needs and no more makes
//! the strip that high in any room. A content that grows in height takes
//! the height given, and the strip with it. Which height a strip is given
//! is its holder's rule, by what the strip itself declares, as for every
//! part: a root and a row hand on the room's height, and a column shares
//! its height by each part's own growth. A scroller passes no declaration
//! up or down, so a strip round a content that grows in height is the
//! same under every holder only where it declares that growth itself, as
//! a frame round such a content does (the kit's views declare it for
//! both).
//!
//! **What its plan holds.** The box (`Plan::size`), its floor of height
//! (`Plan::minimum_height`), and one placement, at index 0: the content's
//! plan where it stands before anything is scrolled, which may be longer
//! than the box along the way. How far it is scrolled is the host's state
//! and is in no plan.
//!
//! A leaf that takes a range of heights (`Child::ranged_leaf`) is another
//! thing: its content is one native view that the engine cannot see into.
//! A scroller's content is a part of the tree, with parts of its own that
//! a walk of the plan reaches.

use crate::allocation::fits;
use crate::part::{Child, Sharing, is_amount};
use crate::plan::{Failure, Placed, Plan, ranged_length, too_high, too_wide};
use crate::{Host, Level, Measured, Point, Sides, Size, validate_measurement};
use std::rc::Rc;

/// The way a scroller scrolls: its content may be longer than it that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In height.
    Down,
    /// In width: a strip.
    Sideways,
}

/// One end of a scroller's range: a length along its way, asked with the
/// length the scroller has across it. That length is unbounded when the
/// scroller is measured (the end when it is as wide as it likes), and when
/// it is planned it is the width its content is planned in (down) or its
/// content's height (sideways). An end that does not depend on it does
/// not read it.
pub type End<'a, H> = Rc<dyn Fn(Level, &<H as Host>::Context, f32) -> f32 + 'a>;

/// The two ends of a scroller's length along its way: it is never shorter
/// than `from`, and, where it has an upper end, one that does not grow is
/// never longer than `up_to`.
///
/// A range that ends below where it starts, or an end that is no length
/// (`is_amount`), is invalid input: a scroller that has one measures as no
/// size, and no plan holds it. So is an upper end on a scroller that
/// grows along its way: growth is shared with no caps along the height,
/// so an end that growth must stop at would be a declaration the engine
/// admits and does not carry out.
pub struct Ranges<'a, H: Host> {
    from: End<'a, H>,
    up_to: Option<End<'a, H>>,
    /// When true, a scroller that does not grow is never longer than its
    /// content: `from` is only how far it may shrink when room is tight.
    shrink_only: bool,
}

impl<'a, H: Host> Ranges<'a, H> {
    /// A range from `from` up, with no upper end.
    pub fn from(from: impl Fn(Level, &H::Context, f32) -> f32 + 'a) -> Self {
        Self {
            from: Rc::new(from),
            up_to: None,
            shrink_only: false,
        }
    }

    /// A range whose floor `from` is what a non-growing scroller may shrink
    /// down to when room is tight, without raising a shorter content up to it.
    pub fn down_to(from: impl Fn(Level, &H::Context, f32) -> f32 + 'a) -> Self {
        Self {
            from: Rc::new(from),
            up_to: None,
            shrink_only: true,
        }
    }

    /// This range, ending at `most`.
    pub fn up_to(mut self, most: impl Fn(Level, &H::Context, f32) -> f32 + 'a) -> Self {
        self.up_to = Some(Rc::new(most));
        self
    }
}

/// The two ends of a range as lengths, asked at one level with one length
/// across.
#[derive(Clone, Copy)]
pub(crate) struct Ends {
    from: f32,
    up_to: Option<f32>,
    shrink_only: bool,
}

impl Ends {
    /// Whether the two make a range: each is a length, and the upper end,
    /// where there is one, is no less than the lower.
    fn is_a_range(self) -> bool {
        is_amount(self.from)
            && self
                .up_to
                .is_none_or(|up_to| is_amount(up_to) && up_to >= self.from)
    }

    /// The two ends, where they are lengths and the range ends below
    /// where it starts: the mistake `Problem::NotARange` reports.
    pub(crate) fn ends_below_its_floor(self) -> Option<(f32, f32)> {
        let up_to = self.up_to?;
        (is_amount(self.from) && is_amount(up_to) && up_to < self.from)
            .then_some((self.from, up_to))
    }

    /// The effective floor for a scroller whose content is `content` long:
    /// when `shrink_only` is set on a non-growing scroller, a shorter content
    /// is never raised up to `from`.
    fn floor(self, grows: bool, content: f32) -> f32 {
        if !grows && self.shrink_only {
            self.from.min(content)
        } else {
            self.from
        }
    }

    /// The length of a scroller's box along its way, for a scroller with
    /// these ends whose content is `content` long, in a `room` that long
    /// (unbounded where nothing limits it): the rule for everything that
    /// ranges (`ranged_length`), with what this scroller wants, which is
    /// its content's length up to its upper end.
    fn length(self, grows: bool, content: f32, room: f32) -> f32 {
        let wanted = self.up_to.map_or(content, |up_to| content.min(up_to));
        ranged_length(grows, self.floor(grows, content), wanted, room)
    }
}

/// One part shown in a box that may be shorter than the part along one
/// way, in which the part scrolls (`Child::scroller`; the module's
/// documentation says how it is measured and planned).
pub struct Scroller<'a, H: Host> {
    pub(crate) content: Child<'a, H>,
    pub(crate) way: Way,
    pub(crate) range: Ranges<'a, H>,
}

impl<'a, H: Host> Scroller<'a, H> {
    /// The part the scroller shows.
    pub fn content(&self) -> &Child<'a, H> {
        &self.content
    }

    /// The way it scrolls.
    pub fn way(&self) -> Way {
        self.way
    }

    /// Whether a scroller with this growth in width and in height grows
    /// along its way: the one place that says which of the two counts.
    ///
    /// The caller gives the growth it has. Measuring and the first step of
    /// planning give the scroller's own declaration (`Sharing::grow`,
    /// `Sharing::grow_height`): a part is measured, and planned across,
    /// before anything is passed to it. The second step of planning and
    /// the check for a scroller that grows past its end give, for the
    /// height, the growth in effect (`Child::grow_height_in_effect`),
    /// which may be what a frame or forms round the scroller pass it.
    /// Growth in width is never passed on.
    pub(crate) fn grows_along(&self, grow: f32, grow_height: f32) -> bool {
        match self.way {
            Way::Down => grow_height > 0.0,
            Way::Sideways => grow > 0.0,
        }
    }

    /// Whether a scroller that `grows` along its way (`grows_along`) grows
    /// past an upper end: it has one. The two together are invalid input
    /// ([`Ranges`]), wherever the growth is found: when the scroller is
    /// measured or planned across, by its own declaration, and in the
    /// second step or the check of a tree, by the growth in effect.
    pub(crate) fn grows_past_its_end(&self, grows: bool) -> bool {
        grows && self.range.up_to.is_some()
    }

    /// The room of the bar of a strip `width` wide whose content is `content`
    /// wide (`Host::BAR`): none where all of it shows.
    fn bar(width: f32, content: f32) -> f32 {
        if fits(content, width) { 0.0 } else { H::BAR }
    }

    /// The room beside what the scroller holds, where there is `room` beside the
    /// scroller: down, all of it but the bar's (`Host::BAR_BESIDE`), and less than
    /// nothing where the bar lies over what is scrolled. What it holds is cut at the
    /// scroller's own box, so the bar of a scroller in it stands no further out than
    /// the content reaches. Sideways, where the content is cut at the edge, none.
    pub(crate) fn room_inside(&self, level: Level, room: Sides) -> Sides {
        match self.way {
            Way::Down => Sides {
                start: room.start,
                end: (room.end.max(0.0) - H::BAR_BESIDE).min(self.content.reach(level).end.reach),
            },
            Way::Sideways => Sides::NONE,
        }
    }

    /// The two ends as they are answered at `level` with `across`, the
    /// length the scroller has across its way, whatever they are.
    pub(crate) fn ends_asked(&self, level: Level, context: &H::Context, across: f32) -> Ends {
        Ends {
            from: (self.range.from)(level, context, across),
            up_to: self
                .range
                .up_to
                .as_ref()
                .map(|up_to| up_to(level, context, across)),
            shrink_only: self.range.shrink_only,
        }
    }

    /// The two ends, asked with `across`, where they are ends this
    /// scroller can have: they make a range, and a scroller that `grows`
    /// along its way does not grow past an upper end ([`Ranges`]). None is
    /// invalid input.
    fn ends(&self, level: Level, context: &H::Context, across: f32, grows: bool) -> Option<Ends> {
        let ends = self.ends_asked(level, context, across);
        (ends.is_a_range() && !self.grows_past_its_end(grows)).then_some(ends)
    }

    /// What a scroller that declares `sharing` measures: in unbounded
    /// room, as everything is measured, with its ends asked an unbounded
    /// length across.
    ///
    /// | | Down | Sideways |
    /// |---|---|---|
    /// | Across, preferred | its content's preferred width | its content's preferred height |
    /// | Across, least | the width its content cannot go below (`WidthCapacity::least`) | its content's minimum height |
    /// | Across, both, where a strip as wide as it prefers scrolls | | higher by its bar's room |
    /// | Along, least | `from` | `from` |
    /// | Along, preferred | `from` where it grows that way; otherwise its content's, no less than `from` and no more than `up_to` | the same |
    ///
    /// Ends that are none this scroller can have, and a content whose own
    /// measurement is no valid size, measure as no size, as an invalid
    /// part does. Nothing is planned here.
    pub(crate) fn measure(
        &self,
        level: Level,
        context: &H::Context,
        sharing: Sharing,
        room: Sides,
    ) -> Measured {
        let inner = (self.content).measured_in(level, context, self.room_inside(level, room));
        if validate_measurement(inner).is_err() {
            return Measured::INVALID;
        }
        let grows = self.grows_along(sharing.grow, sharing.grow_height);
        let Some(ends) = self.ends(level, context, f32::INFINITY, grows) else {
            return Measured::INVALID;
        };
        match self.way {
            Way::Down => Measured {
                preferred: Size::new(
                    inner.preferred.width,
                    ends.length(grows, inner.preferred.height, f32::INFINITY),
                ),
                minimum: Size::new(
                    self.content.width_capacity(inner).least(),
                    ends.floor(grows, inner.preferred.height),
                ),
            },
            Way::Sideways => {
                let width = ends.length(grows, inner.preferred.width, f32::INFINITY);
                let bar = Self::bar(width, inner.preferred.width);
                Measured {
                    preferred: Size::new(width, inner.preferred.height + bar),
                    minimum: Size::new(
                        ends.floor(grows, inner.preferred.width),
                        inner.minimum.height + bar,
                    ),
                }
            }
        }
    }

    /// The scroller's plan in `width` with unbounded height
    /// (`Child::plan_across`), for a scroller that declares `sharing`.
    ///
    /// **Down.** The ends are asked with `width`, the width the content is
    /// planned in. The content is planned across in that width as a root
    /// is, or, where it is centred, alone in it, which puts it in the
    /// middle (`Child::root_across_alone`). The box is `width` wide where
    /// the scroller grows in width, since it was given that width and the
    /// edge of what scrolls is something a person sees; otherwise it is as
    /// wide as what its content spans, as a frame is. With no height to
    /// limit it, it is as high as its ends and its content make it
    /// (`ranged_length`), and its floor of height is `from`.
    ///
    /// **Sideways.** The content is planned across as a root is in
    /// unbounded width, and its height there is the strip's, with the room of
    /// the bar under it where the strip is narrower (`Host::BAR`). The ends are
    /// asked with the content's height; a `from` wider than `width` is the strip's
    /// own failure. A holder allocates the strip's width by its
    /// measurement, whose `from` was asked with no length across, so it
    /// gives the strip no less than that; an end that depends on the
    /// length across can be longer in the plan than it measured, and then
    /// a width its holder thought enough does not hold the strip. The box
    /// is as wide as its ends, its content and `width` make it, and the
    /// content stands at its start, centred or not: what scrolls sideways
    /// has no width left over.
    ///
    /// The box is wider by what hangs over (`over`), so that what the scroller
    /// holds is not cut where it hangs over `room`.
    ///
    /// Ends that are none this scroller can have are invalid input, with
    /// an empty path. A failure planning the content comes up with the
    /// content's step, 0, in front (`Failure`).
    pub(crate) fn plan_across(
        &self,
        level: Level,
        context: &H::Context,
        sharing: Sharing,
        width: f32,
        over: Sides,
        room: Sides,
    ) -> Result<Plan, Failure> {
        let grows = self.grows_along(sharing.grow, sharing.grow_height);
        match self.way {
            Way::Down => {
                let ends = self
                    .ends(level, context, width, grows)
                    .ok_or_else(Failure::invalid)?;
                let content = self
                    .content
                    .root_across_alone(level, context, width, self.room_inside(level, room))
                    .map_err(|failure| failure.in_child(0))?;
                let box_width = if sharing.grow > 0.0 && width.is_finite() {
                    width
                } else {
                    content.span
                };
                let height = ends.length(grows, content.plan.size.height, f32::INFINITY);
                let mut plan = Plan::leaf(Size::new(box_width + over.x(), height));
                plan.minimum_height = ends.floor(grows, content.plan.size.height);
                plan.children.push(Placed {
                    index: 0,
                    position: Point::new(content.box_from(over.start), 0.0),
                    plan: content.plan,
                });
                Ok(plan)
            }
            Way::Sideways => {
                let content = self
                    .content
                    .root_across(level, context, f32::INFINITY, self.room_inside(level, room))
                    .map_err(|failure| failure.in_child(0))?;
                let ends = self
                    .ends(level, context, content.size.height, grows)
                    .ok_or_else(Failure::invalid)?;
                let floor = ends.floor(grows, content.size.width);
                if !fits(floor, width) {
                    return Err(too_wide(floor, width));
                }
                let length = ends.length(grows, content.size.width, width);
                let bar = Self::bar(length, content.size.width);
                let mut plan = Plan::leaf(Size::new(length, content.size.height + bar));
                plan.minimum_height = content.minimum_height + bar;
                plan.children.push(Placed {
                    index: 0,
                    position: Point::new(0.0, 0.0),
                    plan: content,
                });
                Ok(plan)
            }
        }
    }

    /// The scroller's plan in `height`, from `across`, its plan in the
    /// same width with unbounded height (`Child::plan_along`), for a
    /// scroller that declares `sharing`. `grow_height` is the growth in
    /// height in effect for the scroller (`Child::grow_height_in_effect`);
    /// it passes none to its content.
    ///
    /// **Down.** The box's height is settled from what `across` records:
    /// its floor (`from`, asked once, across) and the height it took with
    /// no room to limit it. One that grows in height has the room's; any
    /// other is as high as it was, and no higher than the room
    /// (`ranged_length`). A room lower than its floor is its own failure.
    /// The content's placement is the one from `across`: the content is
    /// not planned again. Growth in height in effect on a scroller with an
    /// upper end is invalid input ([`Ranges`]): the first step sees only
    /// the scroller's own growth, so growth passed by a frame or forms is
    /// found here.
    ///
    /// **Sideways.** The content is planned along what the bar leaves of
    /// `height`, and the strip is as high as the two, with its floor of
    /// height. A failure
    /// there comes up with the content's step, 0, in front.
    pub(crate) fn plan_along(
        &self,
        level: Level,
        context: &H::Context,
        sharing: Sharing,
        height: f32,
        grow_height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        // The first step found growth past an end by the scroller's own
        // declaration; here it is found by the growth in effect.
        let grows = self.grows_along(sharing.grow, grow_height);
        if self.grows_past_its_end(grows) {
            return Err(Failure::invalid());
        }
        match self.way {
            Way::Down => {
                let from = across.minimum_height;
                if !fits(from, height) {
                    return Err(too_high(from, height));
                }
                across.size.height = ranged_length(grows, from, across.size.height, height);
            }
            Way::Sideways => {
                // A plan with no placement is not a scroller's: invalid
                // input.
                let Placed {
                    index,
                    position,
                    plan,
                } = across.children.pop().ok_or_else(Failure::invalid)?;
                let bar = Self::bar(across.size.width, plan.size.width);
                let plan = self
                    .content
                    .plan_along(level, context, (height - bar).max(0.0), 0.0, plan)
                    .map_err(|failure| failure.in_child(0))?;
                across.size.height = plan.size.height + bar;
                across.minimum_height = plan.minimum_height + bar;
                across.children.push(Placed {
                    index,
                    position,
                    plan,
                });
            }
        }
        Ok(across)
    }

    /// Whether this scroller, in `plan`, its own, is no longer than its
    /// floor along its way and its content is longer than its box: what
    /// `Child::boundaries_at_floor` reports for a scroller that grows
    /// along its way. A box that shows its content whole hides nothing,
    /// however little room it was given.
    ///
    /// Down, both numbers are in the plan: its floor is the plan's floor
    /// of height. Sideways, no plan records the floor of a width, so it
    /// is asked again, with the length across that the strip has in the
    /// plan: its content's height, which is in the placement. An end that
    /// depends on the length across answers otherwise there than it
    /// measured, with none. (The first step held the box to the floor at
    /// the height the content had with no room to limit it, which is the
    /// same height unless the second step gave the content another.)
    pub(crate) fn hides_content_at_its_floor(
        &self,
        level: Level,
        context: &H::Context,
        plan: &Plan,
    ) -> bool {
        let Some(content) = plan.children.first() else {
            return false;
        };
        let (length, from, content) = match self.way {
            Way::Down => (
                plan.size.height,
                plan.minimum_height,
                content.plan.size.height,
            ),
            Way::Sideways => (
                plan.size.width,
                self.ends_asked(level, context, content.plan.size.height)
                    .from,
                content.plan.size.width,
            ),
        };
        fits(length, from) && !fits(content, length)
    }
}
