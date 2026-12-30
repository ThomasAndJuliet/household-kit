// SPDX-License-Identifier: GPL-3.0-only

//! The fields of a form: each a label, its control, and one line under the control.

// For the links of the documentation alone
#[cfg(doc)]
use super::TextEntry;
use super::part::item;
use super::text_entry::Under;
use super::{
    IntoPart, Kind, Label, Measure, Name, Part, Status, column, frame, leaf, measures, own_root,
    row_top_aligned,
};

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
/// is one, and the box of a [`TextEntry`] has the colours of a failure with it. What the
/// entry says of itself ([`TextEntry::status`], [`TextEntry::helper`]) is on the same line,
/// where the field has nothing in its place.
///
/// **The label belongs to the control**: assistive technology calls the control by it, but
/// for one that has a name of its own. A field that may be left empty says so in its label,
/// "Folder (optional)", or the others say that they may not, whichever are fewer.
///
/// **A control is as long as what it holds**, which the view says of the field
/// ([`Field::up_to`]). One that nothing was said of is as wide as it would be anywhere.
///
/// **What is said is said of the field.** A word of a part said on the entry itself, a name
/// or a width, makes it a part like any other: the line stands under it, and its box has not
/// the colours of a failure.
///
/// **A field keeps what is in it by its label** as other fields come and go beside it. Two
/// fields of one form with the same label are told apart by a name ([`Field::named`]).
pub struct Field<'a, Message> {
    name: Name,
    label: String,
    control: Control<'a, Message>,
    line: FieldLine,
    most: Option<Measure>,
}

/// The control of a field, once it is known what its line says
type Control<'a, Message> = Box<dyn FnOnce(FieldLine) -> Part<'a, Message> + 'a>;

/// What the line of a [`Field`] says. A view says it of the field, and a control is given it
/// ([`IntoPart::in_a_field`]).
#[derive(Clone, Debug, Default)]
pub struct FieldLine {
    pub(super) helper: Option<String>,
    pub(super) problem: Option<String>,
}

impl<'a, Message: 'a> Field<'a, Message> {
    /// `control`, which `label` stands beside: a [`TextEntry`], or any other part.
    pub fn new(label: impl Into<String>, control: impl IntoPart<'a, Message> + 'a) -> Self {
        let label = label.into();
        Self {
            name: label.clone().into(),
            label,
            control: Box::new(|line| control.in_a_field(line)),
            line: FieldLine::default(),
            most: None,
        }
    }

    /// Known in its form by `name`, and not by its label.
    pub fn named(mut self, name: impl Into<Name>) -> Self {
        self.name = name.into();
        self
    }

    /// A line under the control that helps to fill the field.
    pub fn helper(mut self, words: impl Into<String>) -> Self {
        self.line.helper = Some(words.into());
        self
    }

    /// What is wrong with the field, or nothing. It is said until the application says
    /// nothing.
    pub fn problem(mut self, words: Option<impl Into<String>>) -> Self {
        self.line.problem = words.map(Into::into);
        self
    }

    /// Its control is no wider than `measure`: a port is short, and a path is not.
    pub fn up_to(mut self, measure: Measure) -> Self {
        self.most = Some(measure);
        self
    }

    /// The field with its label beside the control, and with it above
    fn arranged(self) -> [Part<'a, Message>; 2] {
        let label = || Label::new(self.label.clone());
        let control = (self.control)(self.line);
        let control = match self.most {
            Some(most) => control.caps_at(most),
            None => control,
        };
        // It keeps what is typed, the caret and the focus where the label moves above it, and
        // where another field comes or goes before it
        let control = item(control.called(self.label.clone()), "control");
        let beside = frame(Kind::Field, label().into_part()).wide(measures::FIELD_LABEL);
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

/// `control` with the line of its field under it, which assistive technology reads there:
/// for every control that has no such line itself ([`IntoPart::in_a_field`])
pub(super) fn with_a_line<'a, Message: 'a>(
    control: Part<'a, Message>,
    line: FieldLine,
) -> Part<'a, Message> {
    let status = line.problem.map(Status::failure);
    let mistake = status.as_ref().and_then(Status::mistake);
    let line = Under::of(line.helper, status).map(|line| leaf(line.read()));
    let control = frame(Kind::Field, control);
    column(Kind::RowList, [control].into_iter().chain(line)).mistaken(mistake)
}

#[cfg(test)]
#[path = "view_field_tests.rs"]
mod tests;
