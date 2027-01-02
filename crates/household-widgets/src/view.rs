// SPDX-License-Identifier: GPL-3.0-only

//! What an app writes: the layer between an app's view and the layout
//! engine. This module holds everything an app writes against and nothing
//! else: the components, which are values (below); the parts a view is made
//! of, with the words a view says about them (`view_part.rs`: containers,
//! scrollers, names, tips and stages); and the kit's own components
//! ([`Label`], [`Switch`], [`MenuButton`], [`Dropdown`], [`NavigationEntry`],
//! [`SearchBox`], [`PageHeader`]). A view goes to iced as a [`View`], made by [`stages`].
//!
//! # A leaf is a value and one function
//!
//! A leaf is one component as the engine sees it: a label, a button, a
//! switch. Here it is a value, which is its data, and one function, "draw
//! this value in this form" ([`Leaf::view`]). It goes into a view through
//! [`leaf`], which gives the part the layout module's containers take.
//!
//! ```
//! use cosmic::Element;
//! use household_widgets::button::Button;
//! use household_widgets::view::{Kind, Label, Leaf, Level, On, Part, Value, row};
//!
//! // Not hashable, as an app's messages often are not.
//! #[derive(Clone)]
//! enum Message {
//!     Send(Vec<f32>),
//! }
//!
//! // Generic over what it sends, as a shared component is.
//! #[derive(Value)]
//! struct Send<M> {
//!     label: &'static str,
//!     on_press: On<M>,
//! }
//!
//! impl<'a, M: Clone + 'a> Leaf<'a, M> for Send<M> {
//!     fn view(&self, _: Level) -> Element<'a, M> {
//!         Button::primary(self.label)
//!             .on_press_maybe(self.on_press.get())
//!             .into()
//!     }
//! }
//!
//! fn to_row<'a>(to: &'a str) -> Part<'a, Message> {
//!     let send = Send {
//!         label: "Send",
//!         on_press: On::message(Message::Send(vec![1.0])),
//!     };
//!     row(Kind::GroupRelated, [Label::new(to).into(), send.into()])
//! }
//! ```
//!
//! **The value is hashable data.** Everything the drawing reads is in the
//! value, so `#[derive(Value)]` on the component is all an app writes: it
//! is `Hash` over every field ([`Value`]). A field that is not hashable is
//! refused there, which is where to decide what it means: a length is a
//! [`LogicalPixels`], not an `f32`.
//!
//! ```compile_fail,E0277
//! use household_widgets::view::Value;
//!
//! #[derive(Value)]
//! struct Swatch {
//!     side: f32,
//! }
//! ```
//! What the leaf *sends* is not data: a message rides beside it in
//! [`On`], which hashes only whether it is set (a button that can be
//! pressed and one that cannot may differ in size; two buttons that send
//! different messages cannot).
//!
//! **Forms.** A leaf says at which levels its form changes
//! ([`Leaf::forms`]); the default is one form. Its function is given the
//! form, never the level: a leaf with one form is built the same at every
//! level and is asked its size once for all of them, and one with a form
//! from `Strong` is asked once for `Preferred` and `Mild` together.
//!
//! **Sharing.** A leaf says how it takes width beside its neighbours unless
//! the view says otherwise ([`Leaf::width`], [`Width`]): fixed, which is
//! the default; growing; or squeezed to a floor, which is a named measure
//! or a length in text units ([`Extent`], [`measures`]).
//!
//! # What the value buys: answers kept by value
//!
//! A leaf's size depends on its type, its value, the form, the question
//! asked and its surroundings: the renderer's font and text size, which a
//! text that names none is drawn in; what a text made from a style is set
//! in, the interface size among it (`text_style.rs`, "Nothing measured
//! outlasts a change"); and the theme's spacing steps, which a widget of
//! the toolkit's in a leaf takes inside itself, and which follow the
//! desktop's Density setting. (The kit's own spaces are constants,
//! `spacing.rs`.) So an answer is kept under exactly those, from one
//! layout pass to the next (`layout_answers.rs`, "answers kept between
//! passes"), and under nothing else: no key, no revision, no position in
//! the tree, nothing typed by an app.
//!
//! - On a pass where nothing changed, a leaf is asked nothing and is built
//!   once, to be shown. On a first pass it is built three times: for its
//!   size in unbounded room, for its height at the width it is given, and
//!   to be shown.
//! - When one value changes, that leaf is asked again and no other.
//! - Two leaves with the same value share an answer.
//! - An answer cannot be stale: a changed value is a different entry.
//! - Only sizes are kept. What is shown is built fresh on every pass, so a
//!   message sent is always the one in this pass's value.
//!
//! # The one rule a leaf must keep
//!
//! **Its size depends on nothing outside its value and its surroundings.**
//! Not on a clock, not on state it shares with something else, not on what
//! it found the last time it was laid out. [`check`] tests a leaf value for
//! it; every leaf in the kit is tested so, and an app's own leaf gets the
//! same test from one line.
//!
//! A view that keeps geometry between layouts (a scrolling list, with its
//! items' extents and its reading position) is therefore not a leaf of
//! this kind, and three things keep it out:
//!
//! - *The type.* Such a view reads its retained state, which is shared and
//!   changes behind a shared reference (`Cell`, `RefCell`); neither is
//!   [`Hash`], so a component that holds it cannot derive `Hash` and cannot
//!   be a [`Leaf`]. A hand-written `Hash` that leaves the state out is the
//!   one way round, and it is visible where it is written.
//! - *The check.* [`check`] lays the leaf out in a kept tree between two
//!   measurements, as a stage that is shown does, and reports a leaf whose
//!   size is another afterwards.
//! - *What it is instead.* A scroller is a boundary: along the axes in
//!   which it grows its content is not asked at all
//!   (`household_layout::Child::boundary`), and it is made with
//!   `scroll_child`, whose answers last one pass and are dropped when a
//!   stage laid out live is refused.
//!
//! # Type identity
//!
//! The type is part of what an answer is kept under, so that two components
//! with equal data are two entries. A leaf may borrow (`Label::new(&title)`)
//! and so need not be `'static`, which `TypeId` requires. The type's full
//! name stands for it (`std::any::type_name`), hashed with the value. A
//! full name does not always tell two types apart: two types of one name
//! written in two blocks of one function share it. So `#[derive(Value)]`
//! also hashes the place where the type is written (file, line and
//! column), and two such types differ. A `Hash` written by hand does not:
//! two hand-written leaves of one name in one function, with equal data,
//! would share their sizes, and must be given different names.

use crate::layout;
use cosmic::iced::Size;
use cosmic::iced::advanced::layout as native;
use cosmic::iced::advanced::widget::Tree;
use cosmic::{Element, Renderer};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

#[path = "view_button.rs"]
mod button;
pub use button::{ActionButton, IconButton, IconToggle};
#[path = "view_choice.rs"]
pub(crate) mod choice;
pub use choice::Choice;
#[path = "view_command_box.rs"]
mod command_box;
pub use command_box::CommandBox;
#[path = "view_dialog.rs"]
mod dialog;
pub use dialog::Dialog;
#[path = "view_disclosure.rs"]
mod disclosure;
pub use disclosure::{Disclosure, DisclosureWords, chevron};
#[path = "view_gauge.rs"]
mod gauge;
pub use gauge::Gauge;
#[path = "view_group_heading.rs"]
mod group_heading;
pub use group_heading::GroupHeading;
#[path = "view_icon.rs"]
mod icon;
#[path = "view_information_button.rs"]
mod information_button;
pub use crate::mark::Mark;
pub use household_tones::{Meaning, Share, ShareTone};
pub use icon::Icon;
pub use information_button::{InformationButton, ReadOnly};
#[path = "view_label.rs"]
mod label;
// Public so that the path Clippy is given, `view::measure::Measure::named`,
// can be named from an app's clippy.toml too.
#[path = "view_measure.rs"]
pub mod measure;
pub use crate::dropdown::Dropdown;
pub use crate::menu::{Menu, MenuItem};
pub use household_derive::Value;
pub use label::Label;
pub(crate) use label::Text;
#[cfg(test)]
pub(crate) use label::broken_for_tests;
#[path = "view_marks.rs"]
mod marks;
pub use marks::SearchWords;
#[path = "view_menu_button.rs"]
mod menu_button;
pub use measure::{Extent, High, LogicalPixels, Measure, Wide, measures};
pub use menu_button::MenuButton;
#[path = "view_navigation_entry.rs"]
mod navigation_entry;
pub use navigation_entry::NavigationEntry;
#[path = "view_notice.rs"]
mod notice;
pub use notice::Notice;
#[path = "view_nothing_yet.rs"]
mod nothing_yet;
pub use nothing_yet::NothingYet;
pub use switch::Switch;
#[path = "view_list.rs"]
pub(crate) mod list;
#[path = "view_list_row.rs"]
mod list_row;
#[path = "view_page_header.rs"]
mod page_header;
pub use list_row::{ConversationRow, ListRow, RowDetail, RowName, RowValue};
pub use page_header::PageHeader;
#[path = "view_part.rs"]
mod part;
#[path = "view_plan_steps.rs"]
mod plan_steps;
pub use plan_steps::{PlanStep, PlanSteps, StepState};
#[path = "view_pop_up.rs"]
pub(crate) mod pop_up;
pub use pop_up::{PlacedPopUp, PopUp, UnplacedPopUp};
#[path = "view_pressed.rs"]
mod pressed;
#[path = "view_preview.rs"]
mod preview;
#[path = "view_radio.rs"]
mod radio;
#[path = "view_request_card.rs"]
mod request_card;
#[path = "view_row_action.rs"]
mod row_action;
pub use crate::press::RowSelect;
pub use crate::problem::{Differs, Mistake, Problem, ShownInstead};
pub use crate::reading::passage::{Passage, Place};
pub use crate::reason::Reason;
pub use crate::said::{Arranged, Beside, Inside, Made, Name, TipText, Width, Words};
pub use crate::surface::Corners;
pub use preview::{Ground, Swatches, on_ground};
pub use radio::Radio;
pub use request_card::{OpenRequest, ReadyRequest, RequestCard, RequestPlace};
pub use row_action::{RowAction, RowToggle};

#[path = "view_search_box.rs"]
mod search_box;
pub use search_box::SearchBox;
#[path = "view_segments.rs"]
mod segments;
pub use segments::Segments;
#[path = "view_side_bar.rs"]
mod side_bar;
pub use side_bar::{SideBar, SideBarColour};
#[path = "view_slider.rs"]
mod slider;
pub use slider::Slider;
#[path = "view_field.rs"]
mod field;
#[path = "view_figures.rs"]
mod figures;
#[path = "view_switch.rs"]
mod switch;
pub use field::{Field, fields};
pub use figures::{Figures, Outcome, Tally};
#[path = "view_text_entry.rs"]
mod text_entry;
pub use text_entry::{Plain, Secret, Status, TextEntry};
#[path = "view_tickbox.rs"]
mod tickbox;
pub use tickbox::Tickbox;
#[path = "view_toasts.rs"]
pub(crate) mod toasts;
#[cfg(feature = "wait")]
#[path = "view_wait_line.rs"]
mod wait_line;
pub use crate::layout::Level;
pub use crate::layout::faults::Fault;
pub use crate::layout::shown::{NamedPart, Refused, Shown};
pub use crate::list_state::{ListAction, ListState, Reveal, RowFocus, Rows};
pub use crate::spacing::Kind;
pub use crate::text_style::{InterfaceSize, TextStyle, interface_size, set_interface_size};
pub use household_layout::{Dimension, Failure, Way};
pub use list::{
    AnyColumns, ColumnWidth, Columns, Group, List, NewList, OneColumn, PageColumns, list,
};
pub(crate) use part::line;
pub use part::{
    IntoPart, Part, Scroller, Stage, View, column, frame, levels, own_root, row, row_top_aligned,
    scroller, sideways, stages, wrap,
};
#[cfg(feature = "wait")]
pub use wait_line::WaitLine;

/// A leaf: a value, and one function that draws it in a form.
///
/// The value is everything the drawing reads, and it is [`Hash`]: its size
/// is kept under it (the module's documentation). Derive `Hash`; put what
/// the leaf sends in [`On`].
pub trait Leaf<'a, Message>: Hash {
    /// Draw this value in `form`: one of the levels [`Leaf::forms`] names,
    /// and `Level::Preferred` for a leaf with one form.
    fn view(&self, form: Level) -> Element<'a, Message>;

    /// Draw this value in `form`, as [`Leaf::view`] does, where the view said
    /// what stands `beside` the control in it ([`Beside`]). A control with no
    /// words of its own gives its widget the name, and one that cannot be used
    /// the reason, unless that stands there already; the widget tells assistive
    /// technology.
    ///
    /// The default draws it without: a leaf that is no control has nothing to
    /// name. Nothing is shown of it, and no size may follow from it.
    fn view_beside(&self, form: Level, beside: &Beside) -> Element<'a, Message> {
        let _ = beside;
        self.view(form)
    }

    /// The levels at which this leaf's form changes, in order, starting
    /// with `Level::Preferred`. At a level between two of them it is drawn
    /// in the form of the earlier. The default is one form, drawn at every
    /// level.
    fn forms(&self) -> &'static [Level] {
        &[Level::Preferred]
    }

    /// What its tip says while it is drawn in `form` in a box `width` wide,
    /// where the view `said` something of it
    /// ([`IntoPart::tooltip`]) or nothing. The default is what
    /// the view said.
    ///
    /// A leaf with words of its own to say puts them together with the view's
    /// here, each on a line ([`TipText::lines`]): the name of an icon, a reason,
    /// a text that is cut in this width. So a leaf's tip is said in one place,
    /// it is the window's, and [`Leaf::view`] draws none. The words that a leaf
    /// may have now and then are "nothing now" at the other times and not `None`
    /// ([`TipText`] says why).
    fn tip(&self, form: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        let _ = (form, width);
        said
    }

    /// What is wrong with this value, where the view said what stands `beside`
    /// the control in it: a control that has no name, a choice that is not among
    /// the choices. [`View::problems`] reports each, and nothing else asks. The
    /// default finds nothing.
    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        let _ = beside;
        Vec::new()
    }

    /// What is seen of it in `form`, where that is less than its box. A control
    /// that is a word or a picture alone has a box round that which takes the
    /// press and is not seen; it stands by what is seen, in line with the text
    /// above it, and the rest hangs over the room beside it
    /// ([`SeenWithin`]).
    ///
    /// The kit's own controls say it. Any other leaf is seen whole, which is
    /// the default and the only thing it can say.
    fn seen_within(&self, form: Level) -> SeenWithin {
        let _ = form;
        SeenWithin::default()
    }

    /// The corners of its box, where it draws one to its edge: a button, a picture. It
    /// draws them by the same value ([`Corners::radius`]), and its box over all the width it
    /// is given, where the view gives it more than it asks for
    /// ([`grows`](IntoPart::grows), [`wide`](IntoPart::wide)). A pop-up that holds it alone
    /// has its shape ([`popup_surface::holding`](crate::popup_surface::holding)).
    ///
    /// The default is none, for what is only words or has other things beside its box.
    fn corners(&self) -> Option<Corners> {
        None
    }

    /// Whether a press on it asks for a menu, so that something round it must
    /// have one for it to open (`window::menu_control`,
    /// [`MenuButton`]). [`View::problems`] reads it. The default is no.
    fn asks_for_a_menu(&self) -> bool {
        false
    }

    /// How this leaf takes width beside its neighbours, unless the view
    /// says otherwise on the part. The default is fixed.
    fn width(&self) -> Width {
        Width::Fixed
    }
}

/// How far a control's box reaches past what is seen of it, at its start and at
/// its end ([`Leaf::seen_within`]). The default is a box that is seen whole.
///
/// Only the kit makes any other. The numbers are those that its controls are
/// drawn with, and a layout has none of its own to add: where two edges are not
/// in line, a control says something else than it draws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeenWithin(household_layout::Sides);

impl SeenWithin {
    /// A box that reaches `start` and `end` past what is seen.
    pub(crate) const fn sides(start: f32, end: f32) -> Self {
        Self(household_layout::Sides { start, end })
    }
}

/// What is wrong with a control that assistive technology is given `name` for:
/// that it has none, where there is nothing in it ([`Leaf::mistakes`]).
pub(crate) fn unnamed(name: Option<&str>) -> Vec<Mistake> {
    match name {
        Some(name) if !name.trim().is_empty() => Vec::new(),
        _ => vec![Mistake::ControlWithNoName],
    }
}

/// What a leaf sends, riding beside its data: a message or none. It hashes
/// only whether it is set, so two leaves that differ only in the message
/// they send are the same value to the layout, and a component that holds
/// one is a [`Value`] though its message type is not hashable: the derive
/// asks `On<Message>: Hash`, which holds for every `Message`. (The standard
/// `#[derive(Hash)]` would ask `Message: Hash` of a component generic over
/// its message; that is why the kit has its own.)
#[derive(Clone, Copy, Debug)]
pub struct On<Message>(Option<Message>);

impl<Message> On<Message> {
    /// Sends `message`.
    pub fn message(message: Message) -> Self {
        Self(Some(message))
    }

    /// Transforms the message, if set.
    pub fn map<B>(self, f: impl FnOnce(Message) -> B) -> On<B> {
        On(self.0.map(f))
    }

    /// Sends nothing: the control is not active.
    pub fn nothing() -> Self {
        Self(None)
    }

    /// The message, if one is set.
    pub fn get(&self) -> Option<Message>
    where
        Message: Clone,
    {
        self.0.clone()
    }

    /// Whether a message is set.
    pub fn is_set(&self) -> bool {
        self.0.is_some()
    }
}

impl<Message> Default for On<Message> {
    fn default() -> Self {
        Self::nothing()
    }
}

impl<Message> From<Option<Message>> for On<Message> {
    fn from(message: Option<Message>) -> Self {
        Self(message)
    }
}

impl<Message> Hash for On<Message> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.is_some().hash(state);
    }
}

/// Something a leaf holds that its drawing reads and its size does not: what a
/// component makes its messages with, the words marked in a text. It is no
/// part of the leaf's value, as a message in [`On`] is none, so a leaf that
/// differs in nothing else is not asked its size again.
///
/// It is for what cannot change a size, and each use has a test that it does
/// not.
#[derive(Clone, Debug, Default)]
pub(crate) struct Unmeasured<T>(pub(crate) T);

impl<T> Hash for Unmeasured<T> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// Two hashes of the same input at once, 128 bits together: what stands
/// for a leaf's type and value. With 64 bits two different values would
/// share an answer about once in 10^19 pairs; that is already unlikely, and
/// an answer shared wrongly is a wrong size shown quietly, so the second
/// 64 bits are worth one more pass of the hasher over a small value.
struct TwoHashers(
    std::collections::hash_map::DefaultHasher,
    std::collections::hash_map::DefaultHasher,
);

impl Hasher for TwoHashers {
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
        self.1.write(bytes);
    }

    fn finish(&self) -> u64 {
        self.0.finish()
    }
}

/// What a leaf's answers are kept under: its type's name and its value.
fn value_of<'a, Message, L: Leaf<'a, Message>>(leaf: &L) -> layout::Value {
    let mut wide = TwoHashers(Default::default(), Default::default());
    // The second hasher starts from another state.
    wide.1.write_u8(1);
    std::any::type_name::<L>().hash(&mut wide);
    leaf.hash(&mut wide);
    layout::Value {
        hash: (u128::from(wide.0.finish()) << 64) | u128::from(wide.1.finish()),
        forms: leaf.forms(),
    }
}

/// The part for a leaf value: what a row, a column or a stage takes. A
/// component also goes into a container's list by `.into()`, or by one of
/// the sharing words ([`IntoPart`]); this is the same thing as a function.
///
/// The value is hashed once here. Its drawing is called with the form for
/// the level a stage is at, each time the leaf is asked a question that has
/// no kept answer, and once when it is shown.
pub fn leaf<'a, Message: 'a, L: Leaf<'a, Message> + 'a>(value: L) -> Part<'a, Message> {
    let kept_under = value_of(&value);
    let (width, asks) = (value.width(), value.asks_for_a_menu());
    let corners = value.corners();
    let value = Rc::new(value);
    let (tells, mistaken, seen) = (value.clone(), value.clone(), value.clone());
    let draw = move |form, beside: &Beside| value.view_beside(form, beside);
    Part::of_leaf(
        layout::value_child(draw, kept_under)
            .seen_within(move |level| seen.seen_within(kept_under.form(level)).0)
            .with_corners(corners)
            .telling(move |level, width, said| tells.tip(kept_under.form(level), width, said))
            .asking(asks)
            .mistaking(move |beside| mistaken.mistakes(beside)),
        width,
    )
}

/// What [`check`] found: a way in which a leaf's size was not a function of
/// its value.
#[derive(Clone, Debug, PartialEq)]
pub enum Difference {
    /// [`Leaf::forms`] does not start with `Level::Preferred`, or is not in
    /// increasing order.
    Forms,
    /// Built twice in `form` and asked the same thing (its size within
    /// `room`, with as much height as it needs), it gave two sizes.
    BuiltTwice {
        form: Level,
        room: Size,
        first: Size,
        second: Size,
    },
    /// Its size within `room` was `before`; then it was laid out in a kept
    /// tree, as a stage that is shown is; and asked again it gave `after`.
    /// It keeps something between layouts, so it is not a leaf of this
    /// kind.
    AfterShown {
        form: Level,
        room: Size,
        before: Size,
        after: Size,
    },
}

/// The check a leaf must pass: is this value's size a function of the
/// value? Returns every way in which it is not; an empty list is a leaf
/// that may be kept by value. It does not panic.
///
/// For each form the leaf distinguishes it builds the leaf twice and asks
/// each the same two questions (its size in unbounded room, and its height
/// at half that width), which must agree; then it lays the leaf out in a
/// tree that is kept, as when it is shown, and asks again, which must
/// agree with before. A test of a component calls it on a few values:
///
/// ```
/// use household_widgets::view::{Label, check};
///
/// fn the_label_may_be_kept_by_value(renderer: &cosmic::Renderer) {
///     let label = Label::new("Reading column").description("How wide the text is.");
///     assert_eq!(check::<(), _>(&label, renderer), []);
/// }
/// ```
pub fn check<'a, Message: 'a, L: Leaf<'a, Message>>(
    leaf: &L,
    renderer: &Renderer,
) -> Vec<Difference> {
    let mut found = Vec::new();
    let forms = leaf.forms();
    if forms.first() != Some(&Level::Preferred)
        || forms
            .iter()
            .zip(forms.iter().skip(1))
            .any(|(earlier, later)| earlier >= later)
    {
        found.push(Difference::Forms);
    }
    for form in forms.iter().copied() {
        let ask = |room: Size| layout::measure_element_in(|| leaf.view(form), renderer, room, true);
        let unbounded = ask(Size::INFINITE);
        let mut rooms = vec![Size::INFINITE];
        if unbounded.width.is_finite() && unbounded.width > 0.0 {
            rooms.push(Size::new((unbounded.width / 2.0).ceil(), f32::INFINITY));
        }
        let firsts: Vec<Size> = rooms.iter().map(|room| ask(*room)).collect();
        for (room, first) in rooms.iter().zip(&firsts) {
            let second = ask(*room);
            if second != *first {
                found.push(Difference::BuiltTwice {
                    form,
                    room: *room,
                    first: *first,
                    second,
                });
            }
        }
        // Shown: laid out in a tree that is not a disposable measurement,
        // in the narrower room where there is one.
        let mut shown = leaf.view(form);
        let mut tree = Tree::new(shown.as_widget());
        tree.diff(shown.as_widget_mut());
        let room = rooms.last().copied().unwrap_or(Size::INFINITE);
        let _ = shown.as_widget_mut().layout(
            &mut tree,
            renderer,
            &native::Limits::with_compression(
                Size::ZERO,
                room,
                Size::new(room.width.is_infinite(), true),
            ),
        );
        for (room, before) in rooms.iter().zip(&firsts) {
            let after = ask(*room);
            if after != *before {
                found.push(Difference::AfterShown {
                    form,
                    room: *room,
                    before: *before,
                    after,
                });
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "view_button_tests.rs"]
mod button_tests;
#[cfg(test)]
#[path = "view_example_tests.rs"]
pub(crate) mod example_tests;
#[cfg(test)]
#[path = "view_kept_tests.rs"]
mod kept_tests;
#[cfg(test)]
#[path = "view_list_one_stop_tests.rs"]
mod list_one_stop_tests;
#[cfg(test)]
#[path = "view_list_tests.rs"]
mod list_tests;
#[cfg(test)]
#[path = "view_list_windowed_tests.rs"]
mod list_windowed_tests;
#[cfg(test)]
#[path = "view_marks_tests.rs"]
mod marks_tests;
#[cfg(test)]
#[path = "view_menu_tests.rs"]
mod menu_tests;
#[cfg(test)]
#[path = "view_navigation_entry_tests.rs"]
mod navigation_entry_tests;
#[cfg(test)]
#[path = "view_page_header_tests.rs"]
mod page_header_tests;
#[cfg(test)]
#[path = "view_part_tests.rs"]
pub(crate) mod part_tests;
#[cfg(test)]
#[path = "view_popup_shape_tests.rs"]
mod popup_shape_tests;
#[cfg(test)]
#[path = "view_reading_tests.rs"]
mod reading_tests;
#[cfg(test)]
#[path = "view_reason_tests.rs"]
mod reason_tests;
#[cfg(test)]
#[path = "view_review_tests.rs"]
mod review_tests;
#[cfg(test)]
#[path = "view_scroller_tests.rs"]
mod scroller_tests;
#[cfg(test)]
#[path = "view_search_box_tests.rs"]
mod search_box_tests;
#[cfg(test)]
#[path = "view_seen_edge_tests.rs"]
mod seen_edge_tests;
#[cfg(test)]
#[path = "view_stands_on_tests.rs"]
mod stands_on_tests;
#[cfg(test)]
#[path = "view_surface_tests.rs"]
pub(crate) mod surface_tests;
#[cfg(test)]
#[path = "view_switch_tests.rs"]
mod switch_tests;
#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "view_tip_tests.rs"]
mod tip_tests;
#[cfg(test)]
#[path = "view_unseen_tests.rs"]
mod unseen_tests;
