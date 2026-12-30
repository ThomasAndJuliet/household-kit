// SPDX-License-Identifier: GPL-3.0-only

//! What is not as planned in a rendering that was laid out (`Fault`), and
//! the list its widgets share to record it (`Faults`).
//!
//! `Fault` is public in the view layer (`view::Fault`): a view gives its faults
//! to an application's test (`Shown::faults`). It is declared here, in a module
//! of the layout that is not public, because the layout's widgets make it. What
//! it says of the part is beside the mistake that says it too
//! (`problem::Differs`). Neither can be named through
//! `household_widgets::layout`:
//!
//! ```
//! use household_widgets::view::{Differs, Fault};
//! ```
//!
//! ```compile_fail
//! use household_widgets::layout::{Differs, Fault};
//! ```

use crate::problem::Differs;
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
