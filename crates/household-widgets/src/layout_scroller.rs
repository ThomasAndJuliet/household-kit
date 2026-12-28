// SPDX-License-Identifier: GPL-3.0-only

//! A scroller of the tree, drawn: its content, rendered from its own plan,
//! in one native scrollable that has the scroller's box.
//!
//! The geometry is the engine's (`household_layout::Scroller`): the plan
//! has the box, and one placement with the content's plan, which may be
//! longer than the box along the way it scrolls. Nothing is planned here.
//! What the native scrollable does with a content of that size in a box of
//! that size is its own: it clips to the box, moves the content by how far
//! it is scrolled, and passes on the pointer and the operations.
use super::kept::KeepsState;
use super::*;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar};
use household_layout::Way;

/// What a holder holds for the scroller (`placing::Held`), rendered from
/// its plan to stand at `position`: a native scrollable that fills the
/// scroller's box, round a placing widget that holds its content. `Err`
/// where the plan has no placement: it was made for another kind of part.
///
/// The placing widget is what scrolls: it reaches as far as the content
/// does from the corner, the content's position and its size, whatever
/// room the scrollable offers it. Across the way the plan has the content
/// inside the scroller's box, so there it reaches no further than the
/// box: a position and a size added up can come a rounding step past the
/// edge they were worked out from, and the scrollable would be scrolling
/// something wider than itself.
///
/// The scrollable is given its box as the most it may be, with no least
/// size, and fills it. Were the box given to it as fixed lengths, the
/// toolkit would hand it on to the content as the content's least size as
/// well as the scrollable's own.
///
/// `kept_under` is the key a named scroller of a view keeps its reading
/// position under (`KeepsState`, `Rendering::key_of`); an unnamed one, and
/// one that is in no view, has none, and keeps its position by its place
/// in the tree of widgets.
pub(super) fn held<'a, Message: 'a>(
    scroller: &household_layout::Scroller<'a, Native<'a, Message>>,
    level: Level,
    plan: &GeometryPlan,
    position: cosmic::iced::Point,
    at: &Path,
    rendering: &Rendering<'_, 'a, Message>,
    kept_under: Option<String>,
) -> Result<Held<'a, Message>, Path> {
    let Some(Placement {
        geometry: inner,
        position: placed,
        index,
    }) = plan.children.first()
    else {
        return Err(at.clone());
    };
    let inside = at.below(*index);
    let content = scroller
        .content()
        .held(level, inner, *placed, &inside, rendering);
    let (across, down) = (placed.x + inner.size.width, placed.y + inner.size.height);
    let (reaches, direction) = match scroller.way() {
        Way::Down => (
            Size::new(across.min(plan.size.width), down),
            Direction::Vertical(Scrollbar::default()),
        ),
        Way::Sideways => (
            Size::new(across, down.min(plan.size.height)),
            Direction::Horizontal(Scrollbar::default()),
        ),
    };
    let placing = Placing::of(reaches, inside, [content], rendering.faults());
    let scrollable: Element<'a, Message> = cosmic::iced::widget::scrollable(placing)
        .direction(direction)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let element = match kept_under {
        Some(key) => Element::new(KeepsState::new(scrollable, key)),
        None => scrollable,
    };
    Ok(Held::filling(element, position, plan.size, at.clone()))
}
