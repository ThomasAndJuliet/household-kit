// SPDX-License-Identifier: GPL-3.0-only

//! The fields of a form: each a label, its control, and one line under the control.

use super::text_entry::Under;
// For the links of the documentation alone
#[cfg(doc)]
use super::{Dropdown, Mistake, TextEntry, View};
use super::{
    IntoPart, Kind, Label, Name, Part, Status, column, frame, leaf, measures, own_root,
    row_top_aligned,
};
use crate::said::InAField;

/// One field of a form: `label`, the control it is for, and one line under the control that
/// helps or says what is wrong.
///
/// ```
/// use household_widgets::short_text_box::Action;
/// use household_widgets::ShortTextBox;
/// use household_widgets::view::{Field, IntoPart, Part, Switch, TextEntry, fields};
///
/// #[derive(Clone)]
/// enum Message {
///     Harbour(Action),
///     Rings(bool),
/// }
///
/// fn form<'a>(harbour: &'a ShortTextBox, problem: Option<&str>, rings: bool) -> Part<'a, Message> {
///     let harbour = TextEntry::new(harbour, Message::Harbour);
///     let bell = Switch::new(rings, Message::Rings);
///     fields([
///         Field::new("Harbour", harbour)
///             .helper("Its name on the chart")
///             .problem(problem),
///         Field::new("Bell", bell).helper("Rings at high tide"),
///     ])
/// }
/// ```
///
/// **There is one line under the control.** A problem takes the helper's place while there
/// is one. It is said of the field, and marks the [`TextEntry`] in it: the box has the
/// colours of a failure, whatever else was said of the entry, and also where it stands in a
/// row with a button beside it. What an entry says of itself ([`TextEntry::helper`],
/// [`TextEntry::status`]) stands under it as anywhere, over the field's line.
///
/// **The label belongs to the control**, and so does the line: assistive technology calls
/// the control by the one and describes it by the other, but for one that has a name of its
/// own, a button. So a field has one control, and one with two entries in it is reported
/// ([`Mistake::TwoEntriesInAField`]). A field that may be left empty says so in its label,
/// "Folder (optional)", or the others say that they may not, whichever are fewer.
///
/// **A control is as long as what it holds**, which the view says of the control
/// ([`IntoPart::caps_at`]). An entry is no shorter than [`measures::ENTRY`], and one that
/// nothing was said of is as wide as it would be anywhere.
///
/// **A field keeps what is in it by its label** as other fields come and go beside it, and
/// where the labels move above the controls. A label that changes, "Folder on pine" and then
/// "Folder on elm", would have the person who types lose the caret and the focus: such a
/// field is given a name that stays ([`Field::named`]). So are two fields of one form with
/// the same label, of which neither would keep anything by it.
///
/// The other way round, a field with the same label is the same field, whatever it is for.
/// Where the form for pine becomes the form for elm in one view, who types goes on in
/// elm's "Password", and neither entry says that the focus moved. So a field for another
/// thing has another name ([`Field::named`]), or the form is another view
/// ([`View::instance`]).
///
/// Nothing is kept in a pop-up of the [`layout`](crate::layout) module, which reads no
/// names: a field there loses the focus where the form is arranged another way, and
/// may be given that of a neighbour that went; and a [`Dropdown`] or a menu button in one
/// does not open.
///
/// **When a problem is said.** No room is kept for a line that is not there, so a problem
/// can move what is below it. An application says one when the action of the form is
/// pressed, or while the person types in that field. It does not as the focus leaves the
/// field: the press that took the focus away, on "Save", would then end beside its button.
pub struct Field<'a, Message> {
    name: Name,
    label: String,
    control: Part<'a, Message>,
    helper: Option<String>,
    problem: Option<String>,
}

impl<'a, Message: 'a> Field<'a, Message> {
    /// `control`, which `label` stands beside: a [`TextEntry`], or any other part.
    pub fn new(label: impl Into<String>, control: impl IntoPart<'a, Message>) -> Self {
        let label = label.into();
        Self {
            name: label.clone().into(),
            label,
            control: control.into_part(),
            helper: None,
            problem: None,
        }
    }

    /// Known in its form by `name`, and not by its label.
    pub fn named(mut self, name: impl Into<Name>) -> Self {
        self.name = name.into();
        self
    }

    /// A line under the control that helps to fill the field.
    pub fn helper(mut self, words: impl Into<String>) -> Self {
        self.helper = Some(words.into());
        self
    }

    /// What is wrong with the field, or nothing. It is said until the application says
    /// nothing.
    pub fn problem(mut self, words: Option<impl Into<String>>) -> Self {
        self.problem = words.map(Into::into);
        self
    }

    /// The field with its label beside the control, and with it above
    fn arranged(self) -> [Part<'a, Message>; 2] {
        let label = || Label::new(self.label.clone());
        let status = self.problem.map(Status::failure);
        let (is_a_problem, mistake) = (status.is_some(), status.as_ref().and_then(Status::mistake));
        let line = Under::of(self.helper, status);
        let says = InAField {
            line: line.as_ref().map(|line| line.words.as_str().into()),
            is_a_problem,
        };
        // By its name the control keeps what is typed, the caret and the focus where the label
        // moves above it, and a menu that it opens is known by it. Nothing round it has
        // anything to keep.
        let control = frame(Kind::Field, self.control.named_if_not("control"));
        let line = line.map(|line| leaf(line.read()));
        let control = column(Kind::RowList, [control].into_iter().chain(line))
            .mistaken(mistake)
            .in_a_field(says)
            .called(self.label.clone());
        let beside = label().shrinks_to(measures::FIELD_LABEL);
        let beside = frame(Kind::Field, beside).wide(measures::FIELD_LABEL);
        [
            row_top_aligned(Kind::Field, [beside, control.clone()]),
            column(Kind::RowList, [label().into_part(), control]),
        ]
        .map(|field| field.named(self.name.clone()))
    }
}

/// `fields` as the form they are: one under another, all with their labels beside their
/// controls, or, where one of them has not the room for that, all with them above.
///
/// A form as long as its window is in a scroller, and what it does is not a field: its main
/// action stands under the fields.
pub fn fields<'a, Message: 'a>(
    fields: impl IntoIterator<Item = Field<'a, Message>>,
) -> Part<'a, Message> {
    let (beside, above): (Vec<_>, Vec<_>) = (fields.into_iter().map(Field::arranged))
        .map(|[beside, above]| (beside, above))
        .unzip();
    let [beside, above] = [beside, above].map(|fields| column(Kind::GroupSeparate, fields));
    own_root([beside], above)
}

/// One field by itself is a form of one
impl<'a, Message: 'a> From<Field<'a, Message>> for Part<'a, Message> {
    fn from(field: Field<'a, Message>) -> Self {
        fields([field])
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Field<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        self.into()
    }
}

#[cfg(test)]
#[path = "view_field_tests.rs"]
mod tests;
