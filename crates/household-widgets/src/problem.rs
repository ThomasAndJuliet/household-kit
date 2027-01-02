// SPDX-License-Identifier: GPL-3.0-only

//! What is wrong in a view ([`Problem`], [`Mistake`]), and the words it is said in.
//!
//! The layout finds some of it and the view the rest, so it stands below both. An
//! application has these types from `view`.

// For the links of the documentation alone
#[cfg(doc)]
use crate::view::{Fault, IntoPart, Scroller, Shown, View, Words, own_root, scroller, wrap};
use cosmic::iced::Size;

/// What a part in a tree of parts is called, as far as names say it
/// (`layout::Child::names_at`). A report says what is known and no more: a part
/// with no name of its own is not given the name of what holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Names {
    /// The part's name path: the names of the named parts round it,
    /// outermost first, and its own, joined by `/`. Empty where the part
    /// has no name of its own, whatever round it is named.
    pub(crate) part: String,
    /// The name path of the nearest named part that holds it. Empty where
    /// none does.
    pub(crate) holder: String,
    /// Whether the part is the root of the tree: a stage's root, where the
    /// tree is a stage, of which a problem of the stage as a whole is said.
    pub(crate) root: bool,
}

/// A mistake in a view that laying out does not report, or reports only
/// as a stage that does not fit ([`View::problems`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The number of the stage of the view it is in, counted from 0.
    pub stage: usize,
    /// The name path of the part it is about: the names of the named
    /// parts round it, outermost first, and its own, joined by `/`. Empty
    /// where the part has no name of its own: it is then told by what
    /// holds it (`holder`), and is never given that part's name.
    pub part: String,
    /// The name path of the nearest named part that holds that part.
    /// Empty where none does: the part is then in the stage with nothing
    /// named round it, or is the stage's root (`root`).
    pub holder: String,
    /// Whether the part is the stage's root: the problem is then of the
    /// stage as a whole, and a root with no name is called the stage.
    pub root: bool,
    /// What is wrong.
    pub mistake: Mistake,
}

impl Problem {
    /// A mistake in the stage numbered `stage`, about the part called
    /// `names`.
    pub(crate) fn about(stage: usize, names: Names, mistake: Mistake) -> Self {
        Self {
            stage,
            part: names.part,
            holder: names.holder,
            root: names.root,
            mistake,
        }
    }
}

/// What a view showed in place of its last stage in the room, where a part
/// of that stage does not fit ([`Mistake::DoesNotFit`]): what laying the
/// view out did ([`Shown`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownInstead {
    /// The stage, planned in the room it needs at least, in a scroller as
    /// large as the view that scrolls both ways ([`Shown::scrolled`]).
    Scrolled,
    /// Nothing: the stage has no plan in the room it needs at least
    /// either. The cause to look for first is invalid input, which no room
    /// cures (a range that ends below its floor, an own root with an empty
    /// stage), and the other mistakes say which; the other cause is a part
    /// that needs more width than is said for it.
    Nothing,
}

/// What is wrong ([`Problem`]).
///
/// More are found as the kit learns to look for them, so a `match` on one has an
/// arm for the rest. A test asks that there is none, or compares with one that it
/// names.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Mistake {
    /// A scroller that is left at its floor along the way it ranges, the
    /// least length it can have, with part of what it scrolls out of
    /// sight. It was given no room to range in (in a [`wrap`], in a
    /// scroller that scrolls the same way, or in a room too small for
    /// more), or its own cap holds it there (a strip capped at or below
    /// its floor). One that shows all it holds at its floor hides nothing,
    /// and is not reported.
    ScrollerAtItsFloor,
    /// A stage of an own root that shows nothing while another stage of
    /// it shows something ([`own_root`]). The part does not fit anywhere.
    EmptyStage {
        /// The stage's number in the own root, from 0.
        stage: usize,
    },
    /// A cap below the least width the part can have. It is found for
    /// every stage, whatever the room, and what becomes of the part is one
    /// of two things, by what it is.
    ///
    /// **A part that holds others**, which is a container, a strip that
    /// scrolls sideways, and one of the kit's own widgets that is a family
    /// of forms capped as a whole: its parts, or the strip's floor, cannot
    /// be that narrow, and the cap does not hold. The part is as wide as
    /// it needs, and is shown.
    ///
    /// **A component**: asked its size at its cap, its view answers wider.
    /// A component is never wider than its cap, so this one is refused: it
    /// has no plan in any room, and neither has the stage it is in, of the
    /// view or of an own root, which is therefore never shown. An own root
    /// is refused with it where its first or its last stage is the
    /// component, or measures as no size round it. Where such a stage
    /// measures as a size all the same (the component in a column in a
    /// row, or in a row in a column: `household_layout::Child::query` says
    /// why), that stage alone is refused, and the own root shows another
    /// of its stages that fits. In a stage of the view before the last
    /// the stage gives way in every room, and this is the one report of
    /// it. In the view's last stage nothing is shown, and
    /// [`Mistake::DoesNotFit`] says so beside this.
    ///
    /// The sentence names the two, since the two numbers do not say which
    /// the part is.
    CapBelowTheLeastWidth {
        /// The cap, in logical pixels.
        cap: f32,
        /// The least width of the part: what a container's parts or a
        /// strip's floor need, and what a component's view answers at its
        /// cap.
        least: f32,
    },
    /// A scroller told to range up to less than it ranges from
    /// ([`Scroller::up_to`]). It is not a range: the part has no plan, and
    /// neither has any stage that holds it, in any room.
    RangeEndsBelowItsFloor {
        /// What it ranges from, in logical pixels.
        from: f32,
        /// What it ranges up to.
        up_to: f32,
    },
    /// A scroller with an upper end that is given growth in height by
    /// what holds it. Growth has no end to stop at, so the two together
    /// have no plan, nor has any stage that holds them, wherever the
    /// scroller would be given height to grow into: take the upper end
    /// away, or the growth.
    ///
    /// **No part written with the words of this module can make it.** A
    /// [`scroller`] told an upper end ([`Scroller::up_to`]) takes no
    /// height ([`Words::takes_height`]), so nothing declares growth in
    /// height on it and no frame round it passes it any; and a strip has
    /// no upper end. It is said of a part still made with the layout
    /// module's constructors, where the growth and the end are written
    /// separately, because the layout's problem must be said as something
    /// here. It goes when the last such part does.
    GrowsPastItsEnd,
    /// The part does not fit the room it has in the view's last stage,
    /// and so that stage does not fit the view's room. What the view
    /// showed is `shown`. A stage as a whole that does not fit is said of
    /// its root.
    DoesNotFit {
        /// What the view showed.
        shown: ShownInstead,
    },
    /// The part needs `needs` of width where its stage, a stage before
    /// the view's last, had `given` for it, though the stage's own least
    /// width fits the room. Something says less than the part needs: a
    /// least width on it or on a part round it that is below what it
    /// needs. (A cap on a component below what its view can be is another
    /// mistake, [`Mistake::CapBelowTheLeastWidth`].) The stage gave way to
    /// the next, and it does so at every width where its author expects
    /// it, so it is a mistake of the view and no giving way.
    ///
    /// A stage that gives way as a whole (it is wider than the room, by
    /// its own least width), or for height, is what a list of stages is
    /// for, and is not reported.
    LeastWidthUnderstated {
        /// The width the part needs, in logical pixels.
        needs: f32,
        /// The width its stage had for it.
        given: f32,
    },
    /// The part came out, when its stage was laid out, as its plan does
    /// not say ([`Differs`]): a component that is another size than it
    /// said, or a decoration that changes the size it was given. The
    /// stage is shown as it came out.
    NotAsPlanned(Differs),
    /// Two parts or more of one stage have this name path. A name path is
    /// how the specification's test finds a part, how a named scroller's
    /// reading position is kept and how an item of a list keeps what is
    /// in it, so each must be one part's. One that is not is nobody's: its
    /// parts keep what is in them only while nothing about them changes, and
    /// a development build stops when it shows them. Name the holders differently, or the parts
    /// (`row-1`, `row-2`).
    NamePathUsedTwice {
        /// How many parts have it.
        parts: usize,
    },
    /// The part has a menu ([`IntoPart::menu`], [`IntoPart::opens`], a
    /// [`Dropdown`](crate::view::Dropdown)'s list) and no name, nor is it what a
    /// named scroller or own root shows. A menu is known by the name path of
    /// its part, by which it stays with the part while the view changes. So
    /// this menu is not declared, and never opens. Give the part a name.
    MenuWithNoName,
    /// The part is a control that opens a menu
    /// ([`MenuButton`](crate::view::MenuButton)), and no part round it has one, nor
    /// was one said on the control, so its press opens nothing. Say
    /// [`IntoPart::menu`] on the part it stands in, for the menu of that
    /// thing, or [`IntoPart::opens`] on the control. A menu that is empty now
    /// is no mistake.
    OpensNothing,
    /// What is selected in a part goes to the application ([`IntoPart::on_passage`]), and
    /// a text in this part of it has no name of its own. So nothing is sent of a passage in
    /// that text. Name the part that is the text alone; of a component with two texts only
    /// the first has the name.
    PassageInATextWithNoName,
    /// What is selected in a part goes to the application ([`IntoPart::on_passage`]), and
    /// several texts in it have the name of this one. So the application cannot know which
    /// of them it was told of. Name each after what it says: `verse-2`, and not `words`.
    PassageInTextsOfOneName {
        /// How many texts have it.
        texts: usize,
    },
    /// The part has a menu of its own already, and [`IntoPart::menu`] was said
    /// on it again: a [`ListRow`](crate::view::ListRow) with a toggle, buttons
    /// or its own `.menu(..)` builds its menu itself, and a part told a menu
    /// once keeps that one. The menu said last never opens.
    MenuAlready,
    /// The control in the part has what it opens already, and
    /// [`IntoPart::opens`] was said on it: a [`Dropdown`](crate::view::Dropdown)
    /// opens its list, and a control that was told a menu once opens that one.
    /// It keeps what it had, and the menu said last never opens. For a menu of
    /// the part beside what its control opens, say [`IntoPart::menu`].
    OpensAlready,
    /// The part has no name, and is all that a named scroller or own root
    /// shows, by whose name its menu is known; and that one was given a menu
    /// with the same word ([`IntoPart::menu`] on both, or
    /// [`IntoPart::opens`]). To the window the two menus are one, so a press
    /// on either part can open the other's. Give the part a name of its own,
    /// or say one of the two menus alone.
    MenuOfItsHoldersName,
    /// The part, in a list's column, can be no narrower than `needs`, where
    /// the column is said to come down to `least`
    /// ([`ColumnWidth::between`](crate::view::ColumnWidth::between)). The column is then never
    /// narrower than the part, and hiding the part changes that, and with it
    /// the stage the view shows. It is found for every stage, whatever the
    /// room, among the items that are not hidden.
    WiderThanItsColumn {
        /// The least width the column is said to have, in logical pixels.
        least: f32,
        /// The least width the part can have.
        needs: f32,
    },
    /// Two items of one list were given this part's key, or two of its groups
    /// this part's id. A key is what an item keeps its state by and what
    /// [`ListState::reveal`](crate::view::ListState::reveal) finds, so the two items
    /// have one state between them, and the first is the one that is found. It
    /// is said once for each key, of the last part shown that has it; and of
    /// the list's scroller where every item that has it is hidden.
    KeyGivenTwice,
    /// The scroller shows a list whose [`ListState`](crate::view::ListState) another
    /// scroller of the stage shows too. Each of the two moves the one place,
    /// and their items have one state between them. Give each list a state of
    /// its own.
    ListShownTwice,
    /// The scroller shows a list and is in a list itself, in an item or beside
    /// the items. The outer list knows nothing of what is in it. Show the two
    /// beside one another, or one list with more groups.
    ListInAList,
    /// The scroller is a list's, and the list is not in it: the page that was
    /// made round the list's columns
    /// ([`List::in_a_page`](crate::view::List::in_a_page)) leaves them out.
    ListNotInItsPage,
    /// The scroller shows a list whose second column was to begin at the list's
    /// first group, or at a group that it was not given
    /// ([`List::in_two_columns`](crate::view::List::in_two_columns)), so there is one
    /// column. A later group that is given and hidden is no mistake.
    SecondColumnAtNoGroup,
    /// The part is a [`Slider`](crate::view::Slider) with more steps than its rail
    /// prefers to be long, so two values fall on one place of it and some cannot
    /// be chosen by pointing. Give it a larger step, or the setting a box for a
    /// number.
    MoreStepsThanTheRail {
        /// How many steps it has from end to end.
        steps: u32,
        /// How long its rail prefers to be, in logical pixels.
        rail: f32,
    },
    /// The part is a control that assistive technology can say nothing of but
    /// what kind it is: it shows no words of its own, and nothing says what it is
    /// for. A setting's row calls the control in it by its title; elsewhere the
    /// view says it, by the words that stand beside it
    /// ([`IntoPart::called`]). A button or an entry was given no words, or an icon
    /// alone an empty name: such a control is called by its own name and by
    /// nothing else.
    ControlWithNoName,
    /// The part is a [`Dropdown`](crate::view::Dropdown) or [`Segments`](crate::view::Segments)
    /// told that a value is chosen which none of its choices has, so it shows none
    /// chosen. Where a value may be one that is no longer offered, as one read from
    /// a file may, give it a choice of its own, or say that none is chosen.
    ChosenIsNoChoice,
    /// The part is a [`Dropdown`](crate::view::Dropdown) or [`Segments`](crate::view::Segments)
    /// with two choices of one value. A person who takes the second sees the first
    /// chosen.
    TwoChoicesOfOneValue {
        /// The place of the first of them among the choices, from 0.
        first: usize,
        /// The place of the other.
        second: usize,
    },
    /// The part is a [`Dropdown`](crate::view::Dropdown) or [`Segments`](crate::view::Segments)
    /// with a choice that has no words. One that shows its icon alone needs them
    /// too: assistive technology can say nothing else of it.
    ChoiceWithNoWords {
        /// The place of it among the choices, from 0.
        at: usize,
    },
    /// The part is a control, one of its choices or a row of its menu, that cannot be
    /// used and does not say why: `.disabled` was given a text with nothing in it.
    /// It is disabled all the same. Where nothing is in the way, say `None`
    /// ([`Reason`](crate::view::Reason)).
    DisabledWithNoReason,
    /// The part shows an [`Icon`](crate::view::Icon) that was given words with nothing
    /// in them, or whose [`Mark`](crate::view::Mark) was: whoever cannot make out the
    /// drawing is told nothing of it. An icon beside words that say the same is
    /// [`silent`](crate::view::Icon::silent); a mark always says what it marks.
    IconWithNoWords,
    /// The part is a text entry with a [`Status`](crate::view::Status), or a field of a form
    /// with a problem, whose words have nothing in them: its colour says that something is so, and nobody what.
    StatusWithNoWords,
    /// The part is a [`TextEntry`](crate::view::TextEntry) whose border is not seen at rest
    /// ([`borderless_at_rest`](crate::view::TextEntry::borderless_at_rest)), and it is empty
    /// and has no placeholder: nobody sees that there is a box. Give it a placeholder.
    EmptyBoxNotSeen,
    /// The part is a wait line (`view::WaitLine`) for a cancellable wait that
    /// was given no `.cancel(..)` message, so no Cancel button can be shown.
    WaitWithNoCancel,
    /// The part is the control of a [`Field`](crate::view::Field) and has two boxes in it
    /// that are typed into. What the field says is wrong would mark both, and both would be
    /// called by its label. Give each a field of its own.
    TwoEntriesInAField,
    /// The scroller shows a list that has rows ([`Group::rows`](crate::view::Group::rows))
    /// and was asked for in two columns. There is one, as what is built of the rows is
    /// chosen down one column. Give the groups their items, or ask for one column.
    RowsInTwoColumns,
    /// The item stands in a one-stop list
    /// ([`NewList::one_stop`](crate::view::NewList::one_stop)) and holds nothing that
    /// can take the keyboard's focus. Use a [`ListRow`](crate::view::ListRow) or put a
    /// focusable control in it.
    RowWithNoStop,
    /// Rows of a group that chooses together disagree about the space
    /// that must be kept in this arrangement (numbered from one).
    DifferentRowWidth {
        arrangement: usize,
        expected: f32,
        actual: f32,
    },
    /// The scroller shows a list that was given more items
    /// ([`Group::items`](crate::view::Group::items)) than can be built in every view without
    /// the person noticing ([`Mistake::MOST_ITEMS`]). Give a group that can become long
    /// its [`rows`](crate::view::Group::rows).
    TooManyItems {
        /// How many it was given, the hidden ones among them.
        items: usize,
    },
}

impl Mistake {
    /// The most items a list may be given that are no rows. Each is built in every
    /// view, and an event has 4 ms for its view: a thousand rows like a setting's take
    /// 29 ms, so 150 take what there is.
    pub const MOST_ITEMS: usize = 150;
}

/// What limits of `least` to `most` do to a box that is planned `planned`
/// and that they do not admit, as the end of a sentence about the box
/// ("it"): "gives it 32 of width", "makes it at least 110 by 30", or both.
/// Each end of the limits is said only where it does not admit the size,
/// and of it only the way that does not: a decoration often leaves one way
/// unbounded, and that way is not the news.
fn not_admitted(planned: Size, least: Size, most: Size) -> String {
    let gives = match (most.width < planned.width, most.height < planned.height) {
        (true, true) => Some(format!("gives it {} by {}", most.width, most.height)),
        (true, false) => Some(format!("gives it {} of width", most.width)),
        (false, true) => Some(format!("gives it {} of height", most.height)),
        (false, false) => None,
    };
    let makes = match (least.width > planned.width, least.height > planned.height) {
        (true, true) => Some(format!(
            "makes it at least {} by {}",
            least.width, least.height
        )),
        (true, false) => Some(format!("makes it at least {} wide", least.width)),
        (false, true) => Some(format!("makes it at least {} high", least.height)),
        (false, false) => None,
    };
    match (gives, makes) {
        (Some(gives), Some(makes)) => format!("{gives} and {makes}"),
        (Some(said), None) | (None, Some(said)) => said,
        // Limits that admit the size: no rendering records the fault
        // with such, and the type lets anybody write one.
        (None, None) => "does not let it be that size".to_owned(),
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Each sentence says what is known of the part and no more. A
        // part with a name is said by its name path and what holds it; a
        // part with none by what holds it; and a stage's root with none
        // is the stage.
        let holder = if self.holder.is_empty() {
            "the stage".to_owned()
        } else {
            format!("`{}`", self.holder)
        };
        // The part as the subject of a sentence.
        let part = match (self.part.is_empty(), self.root) {
            (false, _) => format!("`{}` in {holder}", self.part),
            (true, true) => "the stage".to_owned(),
            (true, false) => format!("a part with no name in {holder}"),
        };
        // The part said with what it is: "the scroller `a/b` in `a`".
        let the = |what: &str| match (self.part.is_empty(), self.root) {
            (false, _) => format!("the {what} {part}"),
            (true, true) => format!("the {what} at the stage's root"),
            (true, false) => format!("a {what} with no name in {holder}"),
        };
        write!(formatter, "stage {}: ", self.stage)?;
        match self.mistake {
            Mistake::ScrollerAtItsFloor => {
                write!(formatter, "{} is left at its floor", the("scroller"))
            }
            Mistake::EmptyStage { stage } => write!(
                formatter,
                "stage {stage} of {} shows nothing",
                the("own root")
            ),
            Mistake::CapBelowTheLeastWidth { cap, least } => write!(
                formatter,
                "{part} is capped at {cap} and can be no narrower than {least}: a part that \
                 holds others is then as wide as that, and a component is refused, so that the \
                 stage it is in is never shown"
            ),
            Mistake::RangeEndsBelowItsFloor { from, up_to } => write!(
                formatter,
                "{} ranges from {from} up to {up_to}, which is less",
                the("scroller")
            ),
            Mistake::GrowsPastItsEnd => write!(
                formatter,
                "{} has an upper end and is given growth in height",
                the("scroller")
            ),
            Mistake::DoesNotFit {
                shown: ShownInstead::Scrolled,
            } => write!(
                formatter,
                "{part} does not fit: the stage is shown in a scroller"
            ),
            Mistake::DoesNotFit {
                shown: ShownInstead::Nothing,
            } => write!(formatter, "{part} does not fit: nothing is shown"),
            Mistake::LeastWidthUnderstated { needs, given } => write!(
                formatter,
                "{part} needs {needs} of width where its stage had {given} for it, \
                 though the stage's least width fits the room: a least width or a cap on it or \
                 round it is below what it needs, and the stage gave way to the next"
            ),
            Mistake::NotAsPlanned(Differs::InSize { least, most, shown }) => {
                write!(
                    formatter,
                    "{part} came out {} by {} and its plan allows ",
                    shown.width, shown.height
                )?;
                if least == most {
                    write!(formatter, "{} by {}", most.width, most.height)
                } else {
                    write!(
                        formatter,
                        "{} by {} up to {} by {}",
                        least.width, least.height, most.width, most.height
                    )
                }
            }
            Mistake::NotAsPlanned(Differs::InRoom {
                planned,
                least,
                most,
            }) => {
                write!(
                    formatter,
                    "{part} is planned {} by {} and what decorates it {}",
                    planned.width,
                    planned.height,
                    not_admitted(planned, least, most)
                )
            }
            Mistake::NotAsPlanned(Differs::InPadding {
                inside,
                least,
                most,
            }) => {
                write!(
                    formatter,
                    "{part} has a box {} by {} inside its padding by its plan, and its chrome {}",
                    inside.width,
                    inside.height,
                    not_admitted(inside, least, most)
                )
            }
            Mistake::NotAsPlanned(Differs::InShape) => write!(
                formatter,
                "{part} was given a plan that is not its own, and nothing is laid out there"
            ),
            Mistake::NamePathUsedTwice { parts } => {
                write!(
                    formatter,
                    "the name path `{}` is used by {parts} parts",
                    self.part
                )
            }
            Mistake::MenuWithNoName => write!(
                formatter,
                "{part} has a menu, which never opens: a menu is known by the name of its part"
            ),
            Mistake::OpensNothing => write!(
                formatter,
                "{part} opens a menu, and neither it nor anything round it has one"
            ),
            Mistake::PassageInATextWithNoName => write!(
                formatter,
                "{part} is a text whose passages go to the application, and it has no name to be \
                 known by there"
            ),
            Mistake::PassageInTextsOfOneName { texts } => write!(
                formatter,
                "{part} is a text whose passages go to the application, and {texts} texts have \
                 that name"
            ),
            Mistake::MenuAlready => write!(
                formatter,
                "{part} was told its menu, and has one already: it keeps what it had"
            ),
            Mistake::OpensAlready => write!(
                formatter,
                "{part} was told what it opens, and has that already: it keeps what it had"
            ),
            Mistake::MenuOfItsHoldersName => write!(
                formatter,
                "{part} has a menu, and so has what holds it, by whose name both are known: a \
                 part with no name of its own is known by its holder's"
            ),
            Mistake::WiderThanItsColumn { least, needs } => write!(
                formatter,
                "{part} can be no narrower than {needs}, and its list's column is said to come \
                 down to {least}"
            ),
            Mistake::KeyGivenTwice => {
                write!(
                    formatter,
                    "{part} has a key or an id that its list has twice"
                )
            }
            Mistake::ListShownTwice => write!(
                formatter,
                "{} shows a list that another scroller shows too",
                the("scroller")
            ),
            Mistake::ListInAList => {
                write!(formatter, "{} shows a list in a list", the("scroller"))
            }
            Mistake::ListNotInItsPage => write!(
                formatter,
                "{} has a list's page without the list's columns",
                the("scroller")
            ),
            Mistake::SecondColumnAtNoGroup => write!(
                formatter,
                "{} shows a list whose second column begins at no group after its first",
                the("scroller")
            ),
            Mistake::MoreStepsThanTheRail { steps, rail } => write!(
                formatter,
                "{part} is a slider of {steps} steps on a rail that is {rail} long: some of its \
                 values cannot be pointed at"
            ),
            Mistake::ControlWithNoName => write!(
                formatter,
                "{part} is a control with no name for assistive technology: say what stands beside \
                 it with `.called`, or give the icon or the button its name"
            ),
            Mistake::ChosenIsNoChoice => write!(
                formatter,
                "{part} is told that a value is chosen which is none of its choices: it shows \
                 none chosen"
            ),
            Mistake::TwoChoicesOfOneValue { first, second } => write!(
                formatter,
                "{part} has one value in two choices, {first} and {second}, counted from 0: the \
                 second is never shown chosen"
            ),
            Mistake::ChoiceWithNoWords { at } => write!(
                formatter,
                "{part} has a choice with no words, {at} counted from 0: assistive technology can \
                 say nothing of it"
            ),
            Mistake::DisabledWithNoReason => write!(
                formatter,
                "{part} is disabled, or a choice or a menu's row of it is, by a text with nothing \
                 in it: say why, or `None` where nothing is in the way"
            ),
            Mistake::IconWithNoWords => write!(
                formatter,
                "{part} shows an icon, or a mark on one, whose words have nothing in them: give it \
                 words, or make an icon silent beside words that say the same"
            ),
            Mistake::StatusWithNoWords => write!(
                formatter,
                "{part} has a status whose words have nothing in them: say what is so, or `None`"
            ),
            Mistake::EmptyBoxNotSeen => write!(
                formatter,
                "{part} is a text entry with nothing in it, no placeholder and no border at rest, \
                 so it is not seen: give it a placeholder"
            ),
            Mistake::WaitWithNoCancel => write!(
                formatter,
                "{part} is a cancellable wait line with no `.cancel(..)` message: give it one so \
                 the person can cancel it"
            ),
            Mistake::TwoEntriesInAField => write!(
                formatter,
                "{part} is the control of one field and has two text entries in it, which the \
                 field's label and its problem would both be of: give each a field"
            ),
            Mistake::RowsInTwoColumns => write!(
                formatter,
                "{} shows a list with rows, which has one column, in two",
                the("scroller")
            ),
            Mistake::RowWithNoStop => write!(
                formatter,
                "{part} is in a one-stop list and has nothing that can take the keyboard's focus"
            ),
            Mistake::DifferentRowWidth {
                arrangement,
                expected,
                actual,
            } => write!(
                formatter,
                "{part} has different fixed widths or floors in arrangement {arrangement} (needs {actual}, first row {expected})"
            ),
            Mistake::TooManyItems { items } => write!(
                formatter,
                "{} shows a list of {items} items that are all built in every view: a list \
                 has at most {} that are not given as rows",
                the("scroller"),
                Mistake::MOST_ITEMS
            ),
        }
    }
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
