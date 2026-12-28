// SPDX-License-Identifier: GPL-3.0-only

//! How a row, a column and a wrap are measured and planned.

use crate::allocation::{Run, fits, share};
use crate::part::{Child, Composition};
use crate::plan::{Alone, Failure, Placed, Plan, too_wide, valid_measurement};
use crate::{Arrangement, FIT_EPSILON, Host, Level, Measured, Point, Size, WidthCapacity};

/// A visible child of a composition, as planning carries it: its index among
/// the declared children (which its placement records), the child, and its
/// measurement at the level.
type Visible<'c, 'a, H> = (usize, &'c Child<'a, H>, Measured);

/// How high one row of placements is, a row's or one of a wrap's: as high
/// as its tallest placement, and its floor of height is its highest
/// placement floor. A row's plan takes both as its own, and a wrap adds
/// its rows' up and shares a shortage of height between them by them.
struct RowExtent {
    height: f32,
    minimum_height: f32,
}

impl RowExtent {
    /// The extent of the row these placements make.
    fn of(placements: &[Placed]) -> Self {
        let mut extent = Self {
            height: 0.0,
            minimum_height: 0.0,
        };
        for placed in placements {
            extent.height = extent.height.max(placed.plan.size.height);
            extent.minimum_height = extent.minimum_height.max(placed.plan.minimum_height);
        }
        extent
    }
}

impl<'a, H: Host> Composition<'a, H> {
    /// What the arrangement measures from its visible children, each
    /// measured once at the level. A child's minimum width here is the width
    /// it cannot go below (`WidthCapacity::least`). Spacing goes between
    /// visible children only.
    ///
    /// One function with an arm per arrangement, not three: the arms share
    /// the measured children and the gap, and each arm is whole on its own.
    /// The row and the wrap prefer the same size; they differ in the
    /// minimum width, which for a row counts every gap and for a wrap counts
    /// none.
    pub(crate) fn measure(&self, level: Level, context: &H::Context) -> Measured {
        let measured: Vec<_> = self
            .children
            .iter()
            .filter(|child| !child.is_hidden(level))
            .map(|child| (child, child.query(level, context)))
            .collect();
        let mut result = Measured {
            preferred: Size::ZERO,
            minimum: Size::ZERO,
        };
        // What adds up along the arrangement, the preferred and the least
        // in one order (`Run`): the numbers `share` makes again, the same,
        // when the arrangement's room is shared.
        let (mut preferred, mut minimum) = (Run::new(self.spacing), Run::new(self.spacing));
        match self.arrangement {
            // Side by side on one line: the widths and the gaps add up, in
            // the minimum as in the preferred; the height is the tallest.
            Arrangement::Row => {
                for (child, size) in &measured {
                    let least = child.width_capacity(*size).least();
                    preferred.push(size.preferred.width);
                    result.preferred.height = result.preferred.height.max(size.preferred.height);
                    minimum.push(least);
                    result.minimum.height = result.minimum.height.max(size.minimum.height);
                }
                result.preferred.width = preferred.total();
                result.minimum.width = minimum.total();
            }
            // Preferred on one line, as a row. At its minimum width every
            // child has a row of its own, so that width is the widest floor,
            // with no gap. The minimum height is a bound, the tallest child's
            // floor, not the height of the rows at that width: `wrap_across`
            // measures rows.
            Arrangement::Wrap => {
                for (child, size) in &measured {
                    let least = child.width_capacity(*size).least();
                    preferred.push(size.preferred.width);
                    result.preferred.height = result.preferred.height.max(size.preferred.height);
                    result.minimum.width = result.minimum.width.max(least);
                    result.minimum.height = result.minimum.height.max(size.minimum.height);
                }
                result.preferred.width = preferred.total();
            }
            // Stacked: the width is the widest; the heights and the gaps add
            // up, in the minimum as in the preferred.
            Arrangement::Column => {
                for (child, size) in &measured {
                    let least = child.width_capacity(*size).least();
                    result.preferred.width = result.preferred.width.max(size.preferred.width);
                    result.minimum.width = result.minimum.width.max(least);
                    preferred.push(size.preferred.height);
                    minimum.push(size.minimum.height);
                }
                result.preferred.height = preferred.total();
                result.minimum.height = minimum.total();
            }
        }
        result
    }

    /// The arrangement's plan in `width` with unbounded height
    /// (`Child::plan_across`): everything its width decides. Each
    /// arrangement has a function of its own, over the helpers below for
    /// what they share.
    ///
    /// Which part a failure is about (`Failure`). A check on one child (its
    /// measurement is not a valid size; its floor is wider than the room)
    /// is that child's, and so is whatever fails while the child is planned,
    /// which comes up with the child's index in front. A check on the
    /// children together (the room cannot hold every child's floor and the
    /// gaps between them, as `share` finds for a row's widths, a column's
    /// heights or a wrap's rows) is the composition's own, with an empty
    /// path.
    pub(crate) fn plan_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
    ) -> Result<Plan, Failure> {
        match self.arrangement {
            Arrangement::Column => self.column_across(level, context, width),
            Arrangement::Row => self.row_across(level, context, width),
            Arrangement::Wrap => self.wrap_across(level, context, width),
        }
    }

    /// The arrangement's plan in `height`, from `across`, its plan in the
    /// same width with unbounded height (`Child::plan_along`). The widths,
    /// and where each child stands across, are `across`'s and stay.
    pub(crate) fn plan_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        across: Plan,
    ) -> Result<Plan, Failure> {
        match self.arrangement {
            Arrangement::Column => self.column_along(level, context, height, across),
            Arrangement::Row => self.row_along(level, context, height, across),
            Arrangement::Wrap => self.wrap_along(level, context, height, across),
        }
    }

    /// The child a placement of this composition's plan was planned from:
    /// the one at the placement's index among the declared children
    /// (`Placed::index`). A plan that names no child of this composition is
    /// not this composition's: invalid input.
    fn child_at(&self, index: usize) -> Result<&Child<'a, H>, Failure> {
        self.children.get(index).ok_or_else(Failure::invalid)
    }

    /// The visible children, in their declared order, each with its index
    /// among the declared children and its measurement at the level. Every
    /// one is measured first, and then each measurement is checked in order,
    /// so the first that is not a valid size fails the plan with
    /// `InvalidInput` before anything is allocated: that child's failure.
    fn measure_visible(
        &self,
        level: Level,
        context: &H::Context,
    ) -> Result<Vec<Visible<'_, 'a, H>>, Failure> {
        let visible: Vec<_> = self
            .children
            .iter()
            .enumerate()
            .filter(|(_, child)| !child.is_hidden(level))
            .map(|(index, child)| (index, child, child.query(level, context)))
            .collect();
        for (index, _, size) in &visible {
            valid_measurement(*size).map_err(|failure| failure.in_child(*index))?;
        }
        Ok(visible)
    }

    /// A column stacks its visible children from the top, with the spacing
    /// between them, each at the left, or in the middle of the column's
    /// width where the child says so and is narrower than the column
    /// (`Child::centre_width`). The column is then as wide as it was given.
    ///
    /// Across: each child is allocated the column's whole width on its
    /// own, by its capacity and its growth, and is planned at that width
    /// with unbounded height (`Child::across_alone`). Its plan therefore gives the
    /// height it needs at that width, and its floor of height, which is
    /// below its height only for a leaf that takes a range of heights or a
    /// plan that holds one (`LeafHeight`). The column is as wide as its
    /// widest child. The children are then stacked as in unbounded height
    /// (`column_along`), where each has the height it needs.
    fn column_across(
        &self,
        level: Level,
        context: &H::Context,
        width: f32,
    ) -> Result<Plan, Failure> {
        let visible = self.measure_visible(level, context)?;
        let mut result = Plan::leaf(Size::ZERO);
        for (index, child, measured) in visible {
            // The child's width alone: its floor against the column's
            // width. The column is as wide as the widest span of a child:
            // a centred child narrower than the column stands in the
            // middle of the column's width, and spans it.
            let Alone { before, span, plan } = child
                .across_alone(level, context, measured, width)
                .map_err(|failure| failure.in_child(index))?;
            result.size.width = result.size.width.max(span);
            result.children.push(Placed {
                index,
                position: Point::new(before, 0.0),
                plan,
            });
        }
        self.column_along(level, context, f32::INFINITY, result)
    }

    /// Along: the room's height is shared among the children, with the
    /// gaps between them (`share`). What the column needs there is its
    /// children's floors and its gaps, added as the column's own floor of
    /// height is added below, so a column fits the height its plan says it
    /// needs. Each child offers the height it was planned at down to its
    /// floor, and a shortage is shared among the children in proportion to
    /// what each has to give: a child's weight is about width and has no
    /// say here, so a child that keeps its width still gives height. A
    /// child takes a share of a surplus by its `grow_height`. An ordinary
    /// child's height is its floor, so a shortage falls on the parts that
    /// take a range of heights alone, and with none to take it the column
    /// does not fit. A child given a height other than the one it was
    /// planned at is planned along that height (`Child::plan_along`): its
    /// width, and what its width decided, stay. The column's floor of
    /// height is its gaps and every child's floor.
    fn column_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        let proposals = std::mem::take(&mut across.children);
        let children = proposals
            .iter()
            .map(|placed| self.child_at(placed.index))
            .collect::<Result<Vec<_>, _>>()?;
        // The children's heights together against the room: a shortage here
        // is the column's own (`Failure`).
        let heights = share(
            height,
            self.spacing,
            &proposals
                .iter()
                .map(|placed| WidthCapacity {
                    preferred: placed.plan.size.height,
                    minimum: placed.plan.minimum_height,
                    // Every child gives height alike.
                    weight: 1.0,
                })
                .collect::<Vec<_>>(),
            &children
                .iter()
                .map(|child| child.sharing.grow_height)
                .collect::<Vec<_>>(),
            &[],
        )
        .map_err(Failure::of_height)?;
        // The heights and the floors, added in one order (`Run`).
        let (mut heights_run, mut floors) = (Run::new(self.spacing), Run::new(self.spacing));
        for ((placed, child), allocated_height) in proposals.into_iter().zip(children).zip(heights)
        {
            let Placed {
                index,
                position,
                plan: proposal,
            } = placed;
            let geometry = if (allocated_height - proposal.size.height).abs() > FIT_EPSILON {
                child
                    .plan_along(level, context, allocated_height, 0.0, proposal)
                    .map_err(|failure| failure.in_child(index))?
            } else {
                proposal
            };
            let position = Point::new(position.x, heights_run.push(geometry.size.height));
            floors.push(geometry.minimum_height);
            across.children.push(Placed {
                index,
                position,
                plan: geometry,
            });
        }
        across.size.height = heights_run.total();
        across.minimum_height = floors.total();
        Ok(across)
    }

    /// A row sets its visible children side by side on one line from the
    /// left, with the spacing between them, each centred on the row's
    /// height or, for `Child::row_top`, aligned to its top.
    ///
    /// Across: a child's floor is the width it cannot go below
    /// (`WidthCapacity::least`); a floor wider than the row fails it, child
    /// by child in order, before anything is allocated. Then the row's width
    /// is shared among the children, with the gaps between them, by their
    /// capacities: a shortage by weight, a surplus by growth, and each
    /// child is planned at its width with unbounded height (`place_row`).
    fn row_across(&self, level: Level, context: &H::Context, width: f32) -> Result<Plan, Failure> {
        let visible = self.measure_visible(level, context)?;
        for (index, child, measured) in &visible {
            let minimum = child.width_capacity(*measured).least();
            if !fits(minimum, width) {
                return Err(too_wide(minimum, width).in_child(*index));
            }
        }
        let mut result = Plan::leaf(Size::ZERO);
        if !visible.is_empty() {
            let extent = self.place_row(level, context, visible, width, &mut result)?;
            result.size.height = extent.height;
            result.minimum_height = extent.minimum_height;
        }
        Ok(result)
    }

    /// Along: each child is planned along the room's height
    /// (`Child::plan_along`), so a leaf that takes a range of heights takes
    /// at once what the row has, and a child taller than the row fails it
    /// there. This is where a row and a wrap differ: a row has one line, so
    /// the room's height is the line's, and there is no shortage left to
    /// share afterwards. The row is as high as its tallest child, and its
    /// floor of height is its highest floor.
    fn row_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        for placed in std::mem::take(&mut across.children) {
            let Placed {
                index,
                position,
                plan,
            } = placed;
            let plan = self
                .child_at(index)?
                .plan_along(level, context, height, 0.0, plan)
                .map_err(|failure| failure.in_child(index))?;
            across.children.push(Placed {
                index,
                position,
                plan,
            });
        }
        let extent = RowExtent::of(&across.children);
        self.set_on_line(&mut across.children, extent.height);
        across.size.height = extent.height;
        across.minimum_height = extent.minimum_height;
        Ok(across)
    }

    /// A wrap fills rows from the left and starts a new row below when the
    /// next child does not fit beside the ones before it, with the spacing
    /// between children and between rows. A wrap is never top-aligned (only
    /// `Child::row_top` declares that), so its children are centred on their
    /// row's height.
    ///
    /// Across: the children are packed into rows in order by their
    /// floors, the width each cannot go below (`WidthCapacity::least`): a
    /// child whose floor, after a gap, would take its row past the room
    /// starts the next row, and a child whose floor alone is wider than the
    /// room fails the wrap. A row's floors and gaps are added as sharing
    /// adds them (`Run`), so a row packed here is one whose need fits when
    /// it is shared. Each
    /// row is then given the whole width afresh and shared among its
    /// children as a row's is, each child planned with unbounded height
    /// (`place_row`), and the rows are stacked. The plan's floor of height
    /// is the rows' floors and the gaps between them.
    fn wrap_across(&self, level: Level, context: &H::Context, width: f32) -> Result<Plan, Failure> {
        let visible = self.measure_visible(level, context)?;
        // `row` is the row being filled, with `used` its floors and gaps
        // so far; it joins `rows` when the next child does not fit beside
        // it, and after the last child. A row is never empty in `rows`.
        let mut rows: Vec<Vec<Visible<'_, 'a, H>>> = Vec::new();
        let mut row: Vec<Visible<'_, 'a, H>> = Vec::new();
        let mut used = Run::new(self.spacing);
        for (index, child, measured) in visible {
            let minimum = child.width_capacity(measured).least();
            if !fits(minimum, width) {
                return Err(too_wide(minimum, width).in_child(index));
            }
            // The row with this child beside the ones before it.
            let mut with = used;
            with.push(minimum);
            if !row.is_empty() && !fits(with.total(), width) {
                rows.push(std::mem::take(&mut row));
                used = Run::new(self.spacing);
                used.push(minimum);
            } else {
                used = with;
            }
            row.push((index, child, measured));
        }
        if !row.is_empty() {
            rows.push(row);
        }
        let mut result = Plan::leaf(Size::ZERO);
        // The rows' heights and their floors, added in one order (`Run`).
        let (mut heights_run, mut floors) = (Run::new(self.spacing), Run::new(self.spacing));
        for row in rows {
            let (top, start) = (heights_run.begin(), result.children.len());
            let extent = self.place_row(level, context, row, width, &mut result)?;
            // The row was placed from 0 down: it stands at `top`.
            for placed in result.children.iter_mut().skip(start) {
                placed.position.y += top;
            }
            heights_run.end(extent.height);
            floors.push(extent.minimum_height);
        }
        result.size.height = heights_run.total();
        result.minimum_height = floors.total();
        Ok(result)
    }

    /// Along, where the rows stacked are taller than the room: the wrap is
    /// shared as a column of atomic rows. The room is shared among the
    /// rows, with the gaps between them, each offering its height (its
    /// tallest placement's) down to its floor (its highest placement
    /// floor) at weight 1 and with no growth, so a shortage falls on the
    /// rows that hold a leaf that takes a range of heights. A placement
    /// taller than its row's new height is planned along that height
    /// (`Child::plan_along`), so its width, and what its width decided,
    /// stay, and each placement is centred on its row's height. The plan's
    /// floor of height stays the one the rows were first planned with.
    fn wrap_along(
        &self,
        level: Level,
        context: &H::Context,
        height: f32,
        mut across: Plan,
    ) -> Result<Plan, Failure> {
        if fits(across.size.height, height) {
            return Ok(across);
        }
        // The rows are consecutive runs of the placements, in order, so
        // each row takes the next placements, as many as it holds.
        let mut placements = std::mem::take(&mut across.children).into_iter();
        let rows: Vec<Vec<Placed>> = across
            .rows
            .iter()
            .map(|row| placements.by_ref().take(row.len()).collect())
            .collect();
        // The rows together against the room: a shortage here is the
        // wrap's own. What the rows need is their floors and the gaps, the
        // number this plan records as its floor of height.
        let extents: Vec<WidthCapacity> = rows
            .iter()
            .map(|row| {
                let extent = RowExtent::of(row);
                WidthCapacity {
                    preferred: extent.height,
                    minimum: extent.minimum_height,
                    weight: 1.0,
                }
            })
            .collect();
        let heights =
            share(height, self.spacing, &extents, &[], &[]).map_err(Failure::of_height)?;
        let mut given = Run::new(self.spacing);
        for (row, row_height) in rows.into_iter().zip(heights) {
            let top = given.push(row_height);
            let mut row = row
                .into_iter()
                .map(|placed| {
                    if fits(placed.plan.size.height, row_height) {
                        return Ok(placed);
                    }
                    let Placed {
                        index,
                        position,
                        plan,
                    } = placed;
                    let plan = self
                        .child_at(index)?
                        .plan_along(level, context, row_height, 0.0, plan)
                        .map_err(|failure| failure.in_child(index))?;
                    Ok(Placed {
                        index,
                        position,
                        plan,
                    })
                })
                .collect::<Result<Vec<_>, Failure>>()?;
            // The row is set from 0 down, on the height it was given: it
            // stands at `top`.
            self.set_on_line(&mut row, row_height);
            for placed in &mut row {
                placed.position.y += top;
            }
            across.children.extend(row);
        }
        across.size.height = given.total();
        Ok(across)
    }

    /// Place one row of children (never empty), after the rows already in
    /// `result`, as a row and each of a wrap's rows are placed across.
    ///
    /// `width` is shared among the children, with the gaps between them, by
    /// their capacities, a shortage by weight and a surplus by growth
    /// (`share`): what the row needs there is its children's floors and its
    /// gaps, the number the row's measurement gave as its minimum width.
    /// Each child is planned at its width with unbounded height
    /// (`Child::plan_across`). The children are set side by side from the
    /// left, on the row's line (`set_on_line`).
    ///
    /// Width that no child takes is left after the last child, unless a
    /// child is centred (`Child::centre_width`): then half of it goes
    /// before the first centred child and half after the last, and the row
    /// is as wide as it was given. No width is left over while a child
    /// that grows is below its cap.
    ///
    /// The row joins `result.rows` as the indices of its placements, set
    /// from 0 down (a wrap moves each row to where it stands), and the
    /// plan is as wide as its widest row. Returns the row's height and
    /// floor, which the caller adds to its rows' (`Run`).
    fn place_row(
        &self,
        level: Level,
        context: &H::Context,
        row: Vec<Visible<'_, 'a, H>>,
        width: f32,
        result: &mut Plan,
    ) -> Result<RowExtent, Failure> {
        let capacities: Vec<_> = row
            .iter()
            .map(|(_, child, measured)| child.width_capacity(*measured))
            .collect();
        let grows: Vec<_> = row.iter().map(|(_, child, _)| child.sharing.grow).collect();
        // The row's children together against its width: a shortage here is
        // the composition's own.
        let caps: Vec<_> = row.iter().map(|(_, child, _)| child.sharing.cap).collect();
        let widths =
            share(width, self.spacing, &capacities, &grows, &caps).map_err(Failure::of_width)?;
        // The first and the last centred child, counted in this row, where
        // the row can have width left over: no child that grows is below
        // its cap.
        let centred = row
            .iter()
            .position(|(_, child, _)| child.sharing.centred)
            .zip(row.iter().rposition(|(_, child, _)| child.sharing.centred))
            .filter(|_| {
                width.is_finite()
                    && !grows
                        .iter()
                        .zip(&caps)
                        .zip(&widths)
                        .any(|((grow, cap), width)| *grow > 0.0 && width < cap)
            });
        let start = result.children.len();
        let mut along = Run::new(self.spacing);
        for ((index, child, _), allocated) in row.into_iter().zip(widths) {
            let geometry = child
                .plan_across(level, context, allocated)
                .map_err(|failure| failure.in_child(index))?;
            let position = Point::new(along.push(geometry.size.width), 0.0);
            result.children.push(Placed {
                index,
                position,
                plan: geometry,
            });
        }
        // Half of the width left over before the first centred child, and
        // half after the last.
        let mut row_width = along.total();
        let left_over = width - row_width;
        if let Some((first, last)) = centred
            && left_over > 0.0
        {
            for (at, placed) in result.children.iter_mut().skip(start).enumerate() {
                if at > last {
                    placed.position.x += left_over;
                } else if at >= first {
                    placed.position.x += left_over / 2.0;
                }
            }
            row_width = width;
        }
        // The row's placements are the ones pushed since `start`.
        let row = result.children.get_mut(start..).unwrap_or_default();
        let extent = RowExtent::of(row);
        self.set_on_line(row, extent.height);
        result.rows.push((start..result.children.len()).collect());
        result.size.width = result.size.width.max(row_width);
        Ok(extent)
    }

    /// Set the placements of one row on its line, from 0 down, in a row
    /// `height` high: each moved down to the middle of that height, unless
    /// the composition is top-aligned. The height is the row's own (its
    /// tallest placement's, `RowExtent`), or, for a row of a wrap short of
    /// height, the share of the height the row was given.
    fn set_on_line(&self, placements: &mut [Placed], height: f32) {
        for placed in placements {
            placed.position.y = 0.0;
            if !self.top_aligned {
                placed.position.y += (height - placed.plan.size.height) / 2.0;
            }
        }
    }
}
