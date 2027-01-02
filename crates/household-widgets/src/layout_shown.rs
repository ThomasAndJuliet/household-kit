// SPDX-License-Identifier: GPL-3.0-only

//! What a view showed when it was laid out in a room (`Shown`): the
//! account a layout makes of itself, and what is read from it.
//!
//! The types are the view layer's (`view::Shown`, `view::NamedPart`,
//! `view::Refused`): a view gives the account to an application's test
//! (`View::shown`). They are made by the layout of a view's root, which is
//! beside this module (`root::Root`), so they are declared here, where the
//! layout can fill them and nothing else can.

use super::{Child, Differs, Fault, GeometryPlan, Level, NamedProblem, Names};
use crate::said::{Made, Words};
use cosmic::Renderer;
use cosmic::iced::{Point, Rectangle, Size};

/// What a view showed when it was laid out in a room: the one account of
/// a layout.
///
/// Laying a view out makes it (`root::Root`), and nothing else works out
/// which stage is on the screen, which room it was planned in or whether
/// it is scrolled. The stage shown is a function of the plans: the first
/// stage with a plan in the room, or else the last, in the room it needs
/// at least (`household_layout::choose_shown`). Nothing found when the
/// stage is laid out changes which stage that is; what is found then is
/// kept here (`faults`).
///
/// A check has the account of a layout in a tree of its own
/// ([`View::shown`](crate::view::View::shown)) and reads what it reports
/// from it: every named part with its box and its words (`parts`), and the
/// view's problems ([`View::problems`](crate::view::View::problems)).
///
/// It holds the stage shown as a part beside its plan. What a reader wants
/// of a part (its name, its words) is in the part's note, and is read by
/// walking the plan with the parts that made it
/// (`household_layout::Child::walk`). The part is shared with the view and
/// not copied: a part holds what is in it by reference count. What a
/// scroller scrolls is a part of the stage and is in the stage's plan, so
/// a reader plans nothing.
pub struct Shown<'a, Message> {
    /// The room the view was given.
    pub(super) room: Size,
    /// The stage shown; none where no stage has a plan in any room.
    pub(super) laid_out: Option<LaidOut<'a, Message>>,
    /// The stages that have no plan in the room, in order.
    pub(super) refused: Vec<Refused>,
}

/// The stage a view rendered from a plan and laid out (`Shown`).
pub(super) struct LaidOut<'a, Message> {
    /// The stage's number in its list.
    pub(super) stage: usize,
    /// The level the stage is planned at.
    pub(super) level: Level,
    /// The stage's part.
    pub(super) part: Child<'a, Message>,
    /// The stage's plan as the engine made it, which is walked with the
    /// part to read what the parts keep in their notes.
    pub(super) plan: household_layout::Plan,
    /// The same plan as it was rendered: bound to the stage's parts, with
    /// their reports (`Child::bind_geometry`).
    pub(super) geometry: GeometryPlan,
    /// The room that plan was made in: the view's room, or that room made
    /// as wide and as high as the stage needs at least
    /// (`household_layout::Chosen::planned_in`).
    pub(super) planned_in: Size,
    /// Whether that room is larger than the view's, so that the stage is
    /// shown in a scrollable: the engine's answer
    /// (`household_layout::Chosen::in_a_larger_room`).
    pub(super) scrolled: bool,
    /// Where the plan stands in that room
    /// (`household_layout::Chosen::position`).
    pub(super) position: Point,
    /// What was not as planned when the stage was laid out.
    pub(super) faults: Vec<Fault>,
    /// Built items of `.one_stop()` lists that held no focusable control.
    pub(super) no_stop_items: Vec<(u64, crate::said::Name)>,
    /// What is wrong with the names of the texts that the application is told of
    /// (`crate::reading::passage::Mistaken`).
    pub(super) passage_mistakes: Vec<(Names, crate::problem::Mistake)>,
}

/// One named part of the stage a view showed ([`Shown::parts`]).
#[derive(Clone, Debug, PartialEq)]
pub struct NamedPart {
    /// Its name path: the names of the named parts round it, outermost
    /// first, and its own, joined by `/`.
    pub path: String,
    /// Its box in the room the stage was planned in, from that room's top
    /// left corner.
    pub bounds: Rectangle,
    /// What the view says about it: what it was made as and the words
    /// said on it, the value the layout was declared from.
    pub words: Words,
    /// For an own root, the stage it shows: the stage's number in the own
    /// root's list, from 0. The engine's plan records the choice (an own
    /// root's one placement has its stage's number,
    /// `household_layout::Placed::index`), and it is read from the plan
    /// the stage was rendered from. None for a part that is no own root.
    pub stage: Option<usize>,
    /// What the part shows in its box, by what that was made as.
    ///
    /// A part with a space of its own (a row, a column, a wrap, a frame)
    /// shows itself, and so does a component. An own root has no space of
    /// its own: its box is the box of the stage it is in, so it shows
    /// that stage's part. A scroller and a strip have none either, and
    /// show what they scroll. Where what is shown is again such a part,
    /// it is what that one shows, and so on down.
    ///
    /// A drawing has such a part and what it shows as one frame, so this
    /// is what answers for the kind and the arrangement the design gives
    /// that frame ([`Made::kind`](crate::view::Made::kind)).
    pub shows: Made,
}

/// A stage that has no plan in the room a view was given
/// ([`Shown::refused`]): it gave way to a later stage, or it is the view's
/// last and is shown in a larger room, scrolled, or nothing is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The stage's number in its list, from 0.
    pub stage: usize,
    /// Why it has no plan there: what the engine required and what there
    /// was, which length that is of, and the path to the part that does
    /// not fit ([`Failure`](household_layout::Failure)).
    pub why: household_layout::Failure,
}

impl<'a, Message: 'a> Shown<'a, Message> {
    /// The room the view was given.
    pub fn room(&self) -> Size {
        self.room
    }

    /// The number of the stage shown, from 0; none where nothing is shown.
    pub fn stage(&self) -> Option<usize> {
        self.laid_out.as_ref().map(|laid| laid.stage)
    }

    /// The level of the stage shown.
    pub fn level(&self) -> Option<Level> {
        self.laid_out.as_ref().map(|laid| laid.level)
    }

    /// The plan the stage shown was rendered from: its size is the
    /// stage's. A stage that says it is centred is as wide as it came
    /// out, and stands in the room at [`Shown::position`].
    pub fn plan(&self) -> Option<&GeometryPlan> {
        self.laid_out.as_ref().map(|laid| &laid.geometry)
    }

    /// The room the stage shown was planned in: the view's room, or that
    /// room made as wide and as high as the stage needs at least, where
    /// the stage is the view's last and has no plan in the view's room.
    pub fn planned_in(&self) -> Option<Size> {
        self.laid_out.as_ref().map(|laid| laid.planned_in)
    }

    /// Where the stage shown stands in the room it was planned in: at its
    /// top left corner, or, for a stage that says it is centred and came
    /// out narrower than the room, in the middle of the room's width.
    pub fn position(&self) -> Option<Point> {
        self.laid_out.as_ref().map(|laid| laid.position)
    }

    /// Whether the stage shown is scrolled: it is the view's last, it has
    /// no plan in the view's room, and it is shown in the room it needs at
    /// least ([`Shown::planned_in`]), inside a scrollable as large as the
    /// view's room that scrolls both ways. The engine says so when it
    /// chooses the stage (`household_layout::Chosen::in_a_larger_room`),
    /// the layout shows the stage by that answer, and this is the same
    /// answer.
    pub fn scrolled(&self) -> bool {
        self.laid_out.as_ref().is_some_and(|laid| laid.scrolled)
    }

    /// Every stage that has no plan in the view's room, in the order of
    /// the list, each with why: the stages that gave way to the one
    /// shown, and the stage shown where it is scrolled. Where nothing is
    /// shown it is every stage of the view, and the last stage's failure
    /// is the one met in the largest room it was tried in.
    pub fn refused(&self) -> &[Refused] {
        &self.refused
    }

    /// What was not as planned when the stage shown was laid out
    /// ([`Fault`]): a native part of another size than it said. The stage
    /// is shown as it came out all the same.
    /// [`View::problems`](crate::view::View::problems) reports each by
    /// the name of its part.
    pub fn faults(&self) -> &[Fault] {
        self.laid_out
            .as_ref()
            .map_or(&[], |laid| laid.faults.as_slice())
    }

    /// Every named part of the stage shown, in the order planning placed
    /// them: its name path, its box, and what the view says about it
    /// ([`NamedPart`]). Nothing where no stage is shown.
    ///
    /// A name path is the names of the named parts round a part, outermost
    /// first, and its own, joined by `/`. The boxes are read from the plan
    /// the stage was rendered from, and given from the corner of the room
    /// it was planned in. The parts inside a scroller are where they are
    /// before anything is scrolled. Nothing is planned or measured for it.
    pub fn parts(&self) -> Vec<NamedPart> {
        let Some(laid) = &self.laid_out else {
            return Vec::new();
        };
        laid.part.named_parts(laid.level, &laid.plan, laid.position)
    }

    /// Every named part's box in the stage shown, by name path: the path
    /// and the box of each of [`Shown::parts`], in the same order.
    pub fn boxes(&self) -> Vec<(String, Rectangle)> {
        self.parts()
            .into_iter()
            .map(|part| (part.path, part.bounds))
            .collect()
    }

    /// What the plan of the stage shown shows to be wrong: the scrollers
    /// in it that are left at their floor with content hidden
    /// (`Child::problems_planned`), each with the name path of its part
    /// and of what holds it. The stage is not planned again. Nothing
    /// where no stage is shown.
    pub(crate) fn problems_planned(&self, renderer: &Renderer) -> Vec<NamedProblem> {
        let Some(laid) = &self.laid_out else {
            return Vec::new();
        };
        laid.part
            .problems_planned(laid.level, renderer, Ok(&laid.plan))
    }

    /// What the stage shown says wrongly of menus (`Child::menu_mistakes`).
    pub(crate) fn menu_mistakes(&self) -> Vec<(Names, crate::problem::Mistake)> {
        let laid = self.laid_out.as_ref();
        laid.map(|laid| laid.part.menu_mistakes(laid.level, &laid.plan))
            .unwrap_or_default()
    }

    /// What the components of the stage shown were given that they cannot be
    /// (`Child::component_mistakes`).
    pub(crate) fn component_mistakes(&self) -> Vec<(Names, crate::problem::Mistake)> {
        let laid = self.laid_out.as_ref();
        laid.map(|laid| laid.part.component_mistakes(laid.level, &laid.plan))
            .unwrap_or_default()
    }

    /// What is wrong with the names of the texts whose passages go to the application.
    pub(crate) fn passage_mistakes(self) -> Vec<(Names, crate::problem::Mistake)> {
        let laid = self.laid_out.map(|laid| laid.passage_mistakes);
        laid.unwrap_or_default()
    }

    /// What the stage shown says wrongly of lists (`Child::list_mistakes`).
    pub(crate) fn list_mistakes(&self) -> Vec<(Names, crate::problem::Mistake)> {
        let laid = self.laid_out.as_ref();
        laid.map(|laid| {
            laid.part
                .list_mistakes(laid.level, &laid.plan, &laid.no_stop_items)
        })
        .unwrap_or_default()
    }

    /// How each fault of the stage shown differs ([`Shown::faults`]), with
    /// what its part is called: the fault carries the path to its node in
    /// the plan, and the path is turned into names (`Child::names_at`).
    pub(crate) fn named_faults(&self) -> Vec<(Names, Differs)> {
        let Some(laid) = &self.laid_out else {
            return Vec::new();
        };
        laid.faults
            .iter()
            .map(|fault| {
                let names = laid.part.names_at(laid.level, fault.at.steps());
                (names, fault.differs)
            })
            .collect()
    }
}
