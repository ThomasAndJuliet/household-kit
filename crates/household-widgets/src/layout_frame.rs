// SPDX-License-Identifier: GPL-3.0-only

//! Explicit chrome around an ordinary immediate child, using its existing plan.
//!
//! The frame's geometry (its padding round its content, measured and
//! planned) is the engine's (`household_layout::Frame`); here are its
//! declaration, with a native decorator as its chrome or with none, and
//! its rendering.
//!
//! **The two frames.** A frame with native chrome (`framed_child`) is for
//! chrome that must hold its content to work: a button round a card, a
//! menu that opens on a right click, a container that an application
//! styles. The toolkit then decides where the content stands inside the
//! chrome, and the rendering compares what comes of it with the plan. A
//! frame with no chrome (`inset_child`) is for room and nothing else: a
//! kind's inset round the parts of a view. Nothing is put round its
//! content. The frame is a placing widget of the frame's own box, which
//! holds the content at the plan's place, so the content is where the plan
//! says because nothing else was worked out, and the frame's box is a box
//! the kit can paint in from side to side (`crate::surface`).
use super::*;
use cosmic::iced::Padding;
use household_layout::Edge;

/// What goes round a frame's content when it is rendered (the module's
/// documentation): the host's chrome on the engine's frame
/// (`household_layout::Host::Chrome`).
pub(super) enum Chrome<'a, Message> {
    /// A native widget, which this builds round the content it is given.
    Native(ViewMap<'a, Message>),
    /// A row-level native widget (such as a `ListRow`'s `Pressable`), told
    /// whether it is the stop of an item in a `.one_stop()` list so it becomes
    /// focusable even when passive or disabled, without turning controls inside
    /// it into always-stops.
    RowStop(Rc<dyn Fn(Element<'a, Message>, bool) -> Element<'a, Message> + 'a>),
    /// Nothing: the frame is a placing widget of its own box.
    None,
}

// Written by hand, as for `Child`: the decorator is an `Rc`, and a derived
// `Clone` would ask for `Message: Clone`.
impl<Message> Clone for Chrome<'_, Message> {
    fn clone(&self) -> Self {
        match self {
            Self::Native(decorate) => Self::Native(decorate.clone()),
            Self::RowStop(decorate) => Self::RowStop(decorate.clone()),
            Self::None => Self::None,
        }
    }
}

/// Add declared native chrome without flattening a box into a fixed-size leaf.
/// The decorator must add exactly `padding` around its supplied content; native
/// verification rejects disagreement. Include border/shadow allowance here or
/// in another declared outer frame. All geometry, forms, minima, source facts
/// and requested levels of the immediate child remain part of the same engine.
/// Hidden content omits the entire frame and its spacing. Padding must be
/// finite and nonnegative; any other makes the frame invalid
/// (`household_layout::Child::invalid_unless`).
pub fn framed_child<'a, Message: 'a>(
    content: Child<'a, Message>,
    padding: impl Into<Padding>,
    decorate: impl Fn(Element<'a, Message>) -> Element<'a, Message> + 'a,
) -> Child<'a, Message> {
    let padding = padding.into();
    let decorate: ViewMap<'a, Message> = Rc::new(decorate);
    Child::from_part(Part::frame(
        content.part,
        core_padding(padding),
        Chrome::Native(decorate),
        Edge::Seen,
    ))
}

/// [`framed_child`] for a row's primary target: `decorate` is told whether this
/// row stands inside a `.one_stop()` list (propagated down `Rendering` when the
/// view is built), and clears that flag for parts inside the row.
pub(crate) fn framed_row_stop<'a, Message: 'a>(
    content: Child<'a, Message>,
    padding: impl Into<Padding>,
    decorate: impl Fn(Element<'a, Message>, bool) -> Element<'a, Message> + 'a,
) -> Child<'a, Message> {
    let padding = padding.into();
    let decorate = Rc::new(decorate);
    Child::from_part(Part::frame(
        content.part,
        core_padding(padding),
        Chrome::RowStop(decorate),
        Edge::Seen,
    ))
}

/// `content` with `padding` round it and nothing else: a frame with no
/// chrome (the module's documentation). It is measured and planned as a
/// frame with native chrome is, and hidden content omits it as it omits
/// that one. Rendered, it is a placing widget of the frame's box with the
/// content at the plan's place in it, so there is no native widget whose
/// padding could disagree with the frame's. Padding must be finite and
/// nonnegative; any other makes the frame invalid.
///
/// `least_height` is a height the frame is never lower than, its padding
/// included, where there is one (`household_layout::Child::frame_at_least`):
/// the frame is then as high as the larger of its content with the padding
/// and that height, with content that is lower in the middle of what is
/// left. Only a frame with no chrome says one. It holds its content at the
/// plan's place, wherever that is; a native widget round the content would
/// have to be told of the room above it, and would put the content where
/// its own padding does. The least height must be finite and nonnegative
/// as the padding must.
///
/// `surface` is what the frame paints in its own box, where there is one
/// (`crate::surface`): the fill and the corners. A frame holds one part,
/// so it has no gap to draw a line in, and draws none whatever the
/// surface says of lines (`held`). The surface is said here, where the
/// frame is made, because this frame's box is a widget of the kit that
/// can paint; the frame with native chrome takes none, since its chrome
/// paints it.
pub(crate) fn inset_child<'a, Message: 'a>(
    content: Child<'a, Message>,
    padding: impl Into<Padding>,
    least_height: Option<f32>,
    surface: Option<crate::surface::Surface>,
) -> Child<'a, Message> {
    let edge = if surface.is_some() {
        Edge::Seen
    } else {
        Edge::NotSeen
    };
    Child::from_part(Part::frame_at_least(
        content.part,
        core_padding(padding.into()),
        least_height.unwrap_or(0.0),
        Chrome::None,
        edge,
    ))
    .painted(surface)
}

/// Whether a frame has width inside its padding that its content does not
/// take: `room` is what the plan leaves of the frame's width beside the
/// padding and the content. There is such room in a frame that spans the
/// width it was given round content that is narrower: a centred content,
/// which stands in the middle of it
/// (`household_layout::Child::centre_width`), and the content of a frame
/// that grows, where the content does not (`household_layout::Frame`,
/// "The frame's width"). In any other frame the content begins where the
/// padding ends and ends where it begins again. `held` asks this to decide
/// which box the frame's chrome goes round, and whose it is.
///
/// The room is found by subtracting, so a frame whose content fills it can
/// come out a rounding step off nothing; a step within the tolerance of a
/// fit is no room.
fn has_room(room: f32) -> bool {
    room > FIT_EPSILON
}

/// The room beside what a frame holds: the frame's own at the end side, or where it has
/// none, that of what the frame is in, which has so much `beside`. What the box of the
/// part in it hangs over of that room is taken
pub(super) fn beside<Message>(
    frame: &household_layout::Frame<'_, Native<'_, Message>>,
    plan: &GeometryPlan,
    beside: f32,
) -> f32 {
    let room = frame.padding().right;
    match plan.children.first() {
        Some(placed) if room <= 0.0 => room_beside(placed, plan, beside),
        Some(placed) => (room + plan.over.end - placed.geometry.over.end).max(0.0),
        None => room,
    }
}

/// What a holder holds for the frame (`placing::Held`), rendered from its
/// plan to stand at `position`. `Err` where the plan has no placement: it
/// was made for another kind of part.
///
/// **A frame with no chrome** is a placing widget of the frame's box,
/// which holds the content at the plan's place and paints `surface` in
/// the box where the frame was made with one (`inset_child`). Nothing
/// here can differ from the plan that the content's own rendering does
/// not say.
///
/// **A frame with native chrome** is its chrome, a native widget, round a
/// placing widget that holds its content. The chrome paints itself, and
/// such a frame is never made with a surface (`framed_child`), so
/// `surface` is none for it. The chrome is laid out as a plan is
/// committed and compared with the frame's box by the frame's holder.
/// Where it stands its content is its own doing, and is not compared:
/// what is compared inside is the room it leaves, by the placing widget
/// it is given.
///
/// That placing widget is the content's own size, with the content at its
/// corner, and it is the content's box: chrome that does not let it be
/// that size is said of the content (`Differs::InRoom`). Where the frame
/// has width inside its padding that the content does not take
/// (`has_room`: a centred content, or a frame that grows round content
/// that does not), and where the content's box hangs over the padding
/// (`household_layout::Plan::over`), the placing widget is as wide as the
/// padding leaves of the frame's width and as high as the content, with the
/// content at the plan's position less the padding: before its start, where
/// the content hangs over that. That box is no part's own, so chrome
/// that does not let it be that size is said of the frame, whose chrome it
/// is, with the size the frame has inside its padding
/// (`Differs::InPadding`).
pub(super) fn held<'a, Message: 'a>(
    frame: &household_layout::Frame<'a, Native<'a, Message>>,
    level: Level,
    plan: &GeometryPlan,
    position: cosmic::iced::Point,
    at: &Path,
    rendering: &Rendering<'_>,
    surface: Option<crate::surface::Surface>,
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
    let rendering = &rendering.with_beside(beside(frame, plan, rendering.beside));
    let (row_stop, child_rendering) = match frame.chrome() {
        Chrome::Native(_) => (None, *rendering),
        Chrome::RowStop(_) => (Some(rendering.row_is_stop), rendering.without_row_stop()),
        Chrome::None => {
            let content = frame
                .content()
                .held(level, inner, *placed, &inside, rendering);
            let placing = Placing::of(plan.size, at.clone(), [content], rendering.faults());
            let placing = match surface {
                // The gaps of what the frame holds are that part's own,
                // inside the frame's padding: no line is drawn in them
                // from here. So a kind whose surface draws lines has no
                // inset and no least height, either of which would make
                // this frame the kind's box (`spacing::Kind::surface`).
                Some(surface) => placing.painting(surface, Vec::new(), None),
                None => placing,
            };
            return Ok(Held::filling(
                placing.into(),
                position,
                plan.size,
                at.clone(),
            ));
        }
    };
    let padding = frame.padding();
    let within = cosmic::iced::Point::new(placed.x - padding.left, placed.y - padding.top);
    let content = frame
        .content()
        .held(level, inner, within, &inside, &child_rendering);
    let inside_padding = plan.size.width - padding.x();
    let hangs_over = !inner.over.is_none();
    let (size, whose) = if hangs_over || has_room(inside_padding - inner.size.width) {
        (
            Size::new(inside_padding, inner.size.height),
            Whose::Inside(at.clone()),
        )
    } else {
        (inner.size, Whose::Part(inside))
    };
    let placing = Placing::whose(size, whose, [content], rendering.faults());
    let decorated = match (frame.chrome(), row_stop) {
        (Chrome::Native(decorate), _) => decorate(placing.into()),
        (Chrome::RowStop(decorate), Some(is_stop)) => decorate(placing.into(), is_stop),
        _ => return Err(at.clone()),
    };
    Ok(Held::native(decorated, position, plan.size, at.clone()))
}
