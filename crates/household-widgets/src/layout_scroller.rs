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
use super::listed::{self, Listed};
use super::*;
use crate::list_state::ScrolledList;
use crate::scroll::Follows;
use cosmic::iced::widget::scrollable::Direction;
use household_layout::Way;

/// How a scroller keeps how far it is scrolled.
pub(super) struct Keeps<'r, 'a, Message> {
    /// The key it keeps its state under (`KeepsState`): of a named scroller of
    /// a view its name path's (`Rendering::key_of`), and of a list's scroller
    /// the list's. Any other, and every scroller outside a view, has none, and
    /// keeps its state by its place in the tree of widgets.
    pub(super) kept_under: Option<String>,
    /// The list it scrolls, where it is a list's.
    pub(super) list: Option<&'r ScrolledList<'a, Message>>,
}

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
/// **The bar stands beside what is scrolled**, in the room that what is round the
/// scroller keeps at that side ([`Rendering::beside`]): the scrollable reaches over that
/// to the edge of the surface ([`Held::reaching`]), and what it scrolls is as wide as it
/// was planned. So nothing moves where a bar comes or goes. Where that room is narrower
/// than the bar, the bar lies over the end of the content for the rest: over 4 of it
/// before a neighbour in a row whose gap is 4, and over all its own 8 where nothing keeps
/// any room, as in a row without a gap. A page has its room inside the scroller, if that
/// scrolls the whole page.
///
/// `keeps` says how it keeps its reading position ([`Keeps`]). The scroller of
/// a list stands where the list's reader is, for which the native scrollable is
/// in a widget of its own ([`Listed`]).
pub(super) fn held<'a, Message: 'a>(
    scroller: &household_layout::Scroller<'a, Native<'a, Message>>,
    level: Level,
    plan: &GeometryPlan,
    position: cosmic::iced::Point,
    at: &Path,
    rendering: &Rendering<'_, 'a, Message>,
    keeps: Keeps<'_, 'a, Message>,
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
    let content =
        scroller
            .content()
            .held(level, inner, *placed, &inside, &rendering.with_beside(0.0));
    let beside = match scroller.way() {
        Way::Down => rendering.beside,
        Way::Sideways => 0.0,
    };
    let (across, down) = (placed.x + inner.size.width, placed.y + inner.size.height);
    let (reaches, direction) = match scroller.way() {
        Way::Down => (
            Size::new(across.min(plan.size.width), down),
            Direction::Vertical(crate::scroll::bar()),
        ),
        Way::Sideways => (
            Size::new(across, down.min(plan.size.height)),
            // Its lane is in the plan already (`Host::BAR`), so the bar is
            // not told to make one.
            Direction::Horizontal(crate::scroll::bar()),
        ),
    };
    let placing = Placing::of(reaches, inside, [content], rendering.faults());
    let scrollable = cosmic::iced::widget::scrollable(placing)
        .direction(direction)
        .width(Length::Fill)
        .height(Length::Fill);
    let scrollable: Element<'a, Message> = match keeps.list {
        Some(list) => {
            let boxes = listed::boxes(
                scroller.content(),
                level,
                inner,
                *placed,
                list.items.clone(),
            );
            Listed::new(scrollable, list.clone(), boxes).into()
        }
        None => Follows::new(scrollable.into()).into(),
    };
    let element = match keeps.kept_under {
        Some(key) => Element::new(KeepsState::new(scrollable, key)),
        None => scrollable,
    };
    Ok(Held::filling(element, position, plan.size, at.clone()).reaching(beside))
}
