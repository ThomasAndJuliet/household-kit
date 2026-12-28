// SPDX-License-Identifier: GPL-3.0-only

//! What is not as planned in a rendering that was laid out (`Fault`), and
//! the list its widgets share to record it (`Faults`).
//!
//! The two public types are the view layer's (`view::Fault`,
//! `view::Differs`): a view gives its faults to an application's test
//! (`Shown::faults`). They are declared here, in a module of the layout
//! that is not public, because the layout's widgets make them; nothing of
//! them can be named through `household_widgets::layout`:
//!
//! ```
//! use household_widgets::view::{Differs, Fault};
//! ```
//!
//! ```compile_fail
//! use household_widgets::layout::{Differs, Fault};
//! ```

use cosmic::iced::Size;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// Where a node of a plan is: the way down to it from the root of the plan
/// that is rendered, one step for each placement on the way, each step the
/// number of the part among its holder's parts that the placement is of
/// (`Placement::index`). The root's path is empty. A family of forms adds
/// no step, since the form that stands for it has the family's own node.
///
/// A path is what turns a node into the part that made it
/// (`household_layout::Child::part_at`) and so into what the part is
/// called (`Child::names_at`): a fault is reported by it, and a named
/// scroller's reading position is kept under it.
///
/// One is made in two ways only, the root's and one a step below another,
/// and rendering makes them as it walks a part and its plan together. So a
/// path always leads to the node whose widgets carry it, and nothing has
/// to look a node up in a plan afterwards.
///
/// The steps are shared, so that each widget of a node has the path for
/// nothing; behind an `Arc` and not an `Rc`, so that a [`Fault`], which an
/// application is given, can go to another thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Path(Arc<[usize]>);

impl Path {
    /// The path of the root of the plan that is rendered.
    pub(crate) fn root() -> Self {
        Self::default()
    }

    /// The path of the node placed in this one for its part numbered
    /// `step`.
    pub(crate) fn below(&self, step: usize) -> Self {
        Self(self.0.iter().copied().chain([step]).collect())
    }

    /// The steps, outermost first.
    pub(crate) fn steps(&self) -> &[usize] {
        &self.0
    }
}

/// Something of a rendered plan that is not as the plan says, found when
/// the rendering was laid out.
///
/// A plan is made from what the parts say of themselves, and the widgets
/// are then laid out from the plan. The two can differ only where
/// something native is another size than it said: a leaf's view, or a
/// decorator or a frame's chrome that changes the size it was given. Each
/// widget that lays such a thing out checks it against its node of the
/// plan and records a fault where it differs (`Faults`).
///
/// What is done about a fault is said when the plan is rendered
/// (`Faults::refusing`, `Faults::showing`). A list of the layout module
/// (`stages`), a pop-up and a part's own view (`Child::view`) refuse what
/// has one. A view shows its stage as it came out and reports each fault
/// by the name of its part
/// ([`Shown::faults`](crate::view::Shown::faults),
/// [`Mistake::NotAsPlanned`](crate::view::Mistake::NotAsPlanned)).
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    /// Which node of the plan, by the way to it ([`Path`]).
    pub(super) at: Path,
    /// How what was laid out differs from that node.
    pub differs: Differs,
}

/// How a part that was laid out differs from its plan ([`Fault`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Differs {
    /// A native part came out `shown`, where its plan allows `least` to
    /// `most`: the two are the same size but for a leaf that takes a range
    /// of heights and was given one without being asked.
    InSize {
        least: Size,
        most: Size,
        shown: Size,
    },
    /// What decorates a part does not let it be its plan's size,
    /// `planned`. The decoration gave the part limits of `least` to
    /// `most`, and they do not admit that size: `most` is less room than
    /// it (the decoration pads where the plan knows of no padding or of
    /// less, or has a smaller size of its own), or `least` is more than it
    /// (the decoration has a size of its own and pads less than its frame
    /// declares, and hands what is left on as a least size). A way the
    /// decoration leaves unbounded is infinite in `most`.
    ///
    /// The part itself is its plan's size whatever it is given, so what
    /// follows from the fault is that it does not stand where its plan
    /// says inside the decoration, or hangs out of it.
    InRoom {
        planned: Size,
        least: Size,
        most: Size,
    },
    /// A frame's chrome does not let what its padding leaves inside it be
    /// the size its plan has there, `inside`. It is said of the frame, and
    /// only where no part's own box is all that is inside the chrome.
    /// That is a frame that spans the width it was given round content
    /// that does not take all of it: a centred content, or the content of
    /// a frame that grows where the content does not. What its chrome
    /// goes round is then a box as wide as the frame less its padding,
    /// with the content in it. The chrome gave that box limits of `least`
    /// to `most`, which do not admit it, as [`Self::InRoom`] says of a
    /// part's own box: the chrome pads more than the frame declares, or
    /// less with a size of its own.
    ///
    /// The content may have room enough all the same. What follows from
    /// the fault is that it does not stand where its plan says.
    InPadding {
        inside: Size,
        least: Size,
        most: Size,
    },
    /// A plan that is not this part's: it was not bound to the part, or
    /// one of its placements names a part the part does not have, or it
    /// lacks what the part's structure needs (the one placement of a
    /// frame, a scroller or an own root, the sizes a leaf's view may
    /// take). Nothing is laid out there. The same is said where the
    /// tree of widgets has no place for what a part holds, which no
    /// layout through this module makes.
    ///
    /// Not found: a composition's plan that places fewer parts than the
    /// composition has. Each placement says which part it places, so
    /// the parts it does place are rendered where it says, and a part it
    /// leaves out is not rendered, as a hidden one is not. The engine
    /// makes no such plan; one can be made through the plan's public
    /// fields.
    InShape,
}

/// What is done with a rendering in which something is not as planned.
#[derive(Clone, Copy, PartialEq)]
enum WithAFault {
    /// The rendering is refused: its caller shows something else, and
    /// until then nothing of it is operated on, so that a surface nobody
    /// accepted publishes no report and no region and is not found by
    /// an operation that looks for what can take the focus. Only
    /// operations are withheld (`Faults::operated_on`): an event still
    /// reaches what a refused rendering holds, for as long as its caller
    /// keeps it.
    Refused,
    /// The rendering is shown as it came out, and operated on like any
    /// other; its caller reports the faults.
    Shown,
}

/// The faults of one rendering, shared by every widget of it that checks
/// itself against the plan: each is given a handle on the one list when it
/// is built, and records what it finds when it is laid out. The list only
/// ever holds faults: nothing is taken out of it to mean something else.
///
/// With the list goes the rule for a fault, which whoever renders says
/// once (`refusing`, `showing`) and every widget of the rendering asks in
/// one place (`operated_on`).
///
/// The list is in a `Cell` and is taken out to be read or added to, so no
/// borrow is ever held and there is no path that can panic.
#[derive(Clone)]
pub(crate) struct Faults {
    found: Rc<Cell<Vec<Fault>>>,
    rule: WithAFault,
}

impl Faults {
    /// An empty list for a rendering that is refused where something
    /// differs: a stage of a list of the layout module, a pop-up, a part's
    /// own view.
    pub(crate) fn refusing() -> Self {
        Self {
            found: Rc::default(),
            rule: WithAFault::Refused,
        }
    }

    /// An empty list for a rendering that is shown as it comes out: a
    /// stage of a view.
    pub(crate) fn showing() -> Self {
        Self {
            found: Rc::default(),
            rule: WithAFault::Shown,
        }
    }

    /// Record that the node at `at` differs. An equal fault is
    /// recorded once: a widget laid out again finds what it found before,
    /// and so may two checks of one box (a part's own and its
    /// decoration's), and what is reported does not depend on how often.
    pub(super) fn found(&self, at: &Path, differs: Differs) {
        let fault = Fault {
            at: at.clone(),
            differs,
        };
        let mut faults = self.found.take();
        if !faults.contains(&fault) {
            faults.push(fault);
        }
        self.found.set(faults);
    }

    /// Whether nothing differs: what was laid out is as its plan says.
    pub(crate) fn is_empty(&self) -> bool {
        let faults = self.found.take();
        let empty = faults.is_empty();
        self.found.set(faults);
        empty
    }

    /// Whether the widgets of this rendering are operated on (the
    /// keyboard, the reports and regions a part publishes): always where
    /// the rendering is shown whatever differs, and only while nothing
    /// differs where it is refused. A fault can be found after the
    /// rendering's caller last looked, by a widget that lays its content
    /// out later than its holder's layout, so this is asked at each
    /// operation and not decided once.
    pub(super) fn operated_on(&self) -> bool {
        match self.rule {
            WithAFault::Shown => true,
            WithAFault::Refused => self.is_empty(),
        }
    }

    /// A copy of the faults recorded so far.
    pub(super) fn all(&self) -> Vec<Fault> {
        let faults = self.found.take();
        let all = faults.clone();
        self.found.set(faults);
        all
    }

    /// Forget what was recorded, before the same widgets are laid out
    /// again.
    pub(crate) fn clear(&self) {
        self.found.set(Vec::new());
    }
}
