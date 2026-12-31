// SPDX-License-Identifier: GPL-3.0-only

//! A Settings page: its header, its search, its navigation and its sections,
//! in the arrangement its room allows.
//!
//! **It is a view, and not a part.** Which of its stages is shown depends on
//! the height of the room as well as its width: how much of the page can stay
//! where it is while the settings scroll. A part that chooses its own
//! arrangement goes by width alone ([`own_root`](crate::view::own_root)), and
//! the stage list of a view goes by both ([`stages`]). So the page is the view
//! of a window, or of a pane that stands beside others.
//!
//! **The stages**, each for a smaller room than the one before:
//!
//! 1. the navigation as a list at the side, and the cards in two columns;
//! 2. the same, with the cards in one column;
//! 3. the navigation above the cards, in a row that wraps;
//! 4. the same, on one line that scrolls sideways;
//! 5. everything in one scroller, the navigation wrapping again.
//!
//! In the first four only the cards scroll. Their widths are said once, here
//! ([`measures`]), so a page changes its arrangement at one width in every
//! application.
//!
//! **A search moves nothing.** The columns are as wide whatever is in them
//! ([`ColumnWidth`]), and every section keeps its entry in the navigation: one
//! that has nothing to show cannot be pressed, and says so in its tip. Where no
//! section has anything, a line in the list's scroller says that. So the stage
//! is the same one before and after.
//!
//! **Every part has one name in every stage**: the search box is `search/box`
//! wherever it stands, and so keeps its caret from one stage to the next.

use super::SettingsSection;
use super::filter::Filter;
use super::state::{Action, Done, State};
use crate::spacing::Kind;
use crate::view::{
    ColumnWidth, Columns, Extent, Group, High, Icon, IntoPart, Label, List, Name, NavigationEntry,
    PageHeader, Part, SearchBox, Switch, View, column, list, row, scroller, sideways, stages, wrap,
};
use std::rc::Rc;

/// How wide the page's parts are.
pub(crate) mod measures {
    use crate::spacing::SPACE_M;
    use crate::view::Measure;

    /// The least width a card is made for: one whose settings have short titles
    /// needs no more, and is not to need more as a setting in it opens.
    const NARROWEST: f32 = 200.0;

    /// The list of sections at the side.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const SECTIONS: Measure = Measure::named("SECTIONS", 220.0);
    /// The least width of each of two columns of cards.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const CARD_COLUMN: Measure = Measure::named("CARD_COLUMN", 480.0);
    /// The least width of one column of cards beside the list of sections.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const CARD_BESIDE: Measure = Measure::named("CARD_BESIDE", 660.0);
    /// The most a column of cards is given.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const CARD: Measure = Measure::named("CARD", 720.0);
    /// The least width of the label of a setting that belongs to another: what
    /// the narrowest card leaves beside the row's inset at both sides and the
    /// indent. So a setting that opens makes no card wider than its room.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub(crate) const INNER_LABEL: Measure =
        Measure::named("INNER_LABEL", NARROWEST - 2.0 * SPACE_M - SPACE_M);
}

/// The least height the cards scroll in: a section's heading and its first row
/// whole, where the row is one line. In a lower room the page scrolls whole.
pub(crate) const CARDS_FLOOR: Extent<High> = Extent::lines(4);

/// What the page says of itself, in the application's language.
#[derive(Clone, Debug)]
pub struct PageWords {
    /// What the search box shows while it is empty: "Search settings"
    pub search: String,
    /// The words of the switch beside it: "Show changed only"
    pub changed_only: String,
    /// Why a section's entry cannot be pressed: "Nothing here matches"
    pub no_match_here: String,
    /// What is said where the filter leaves nothing at all: "No setting
    /// matches"
    pub no_match: String,
}

/// A Settings page. The application writes its sections and keeps the page's
/// [`State`]; the page arranges them, filters them, marks what was searched for
/// and shows which sections are being read.
///
/// It is given **every section, always**: what a filter hides is the page's to
/// say. A section with no item is not on the page. An id is given once in the whole page, a
/// setting's among the items and a section's among the sections, so a link
/// needs no more than the setting's ([`State::open_at`]).
///
/// ```
/// use household_widgets::settings::{
///     Action, PageWords, SettingRow, SettingsPage, SettingsSection, State,
/// };
/// use household_widgets::view::{PageHeader, Switch, View};
///
/// struct App {
///     settings: State,
///     words: PageWords,
///     bell: bool,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Settings(Action),
///     Close,
///     Bell(bool),
/// }
///
/// impl App {
///     fn settings(&self) -> View<'_, Message> {
///         let bell = Switch::new(self.bell, Message::Bell);
///         SettingsPage::new(&self.settings, Message::Settings, &self.words)
///             .header(PageHeader::new("Settings").back(Message::Close, "Back"))
///             .sections([SettingsSection::new("harbour", "Harbour")
///                 .rows([("bell", SettingRow::new("Ring the bell at high tide", bell))])])
///             .into()
///     }
/// }
/// ```
///
/// The page's parts are `title`, `search` (in it `box`, `changed` and what the
/// application has after them, `after`), and `settings`, which has the navigation,
/// `sections`, and the cards, `cards`, in which the line that says that nothing
/// matches is `nothing`. All are under `settings-view`.
pub struct SettingsPage<'a, Message> {
    state: &'a State,
    send: Rc<dyn Fn(Action) -> Message + 'a>,
    words: &'a PageWords,
    header: Option<PageHeader<'a, Message>>,
    after_search: Option<Part<'a, Message>>,
    second_column: Option<Name>,
    sections: Vec<SettingsSection<'a, Message>>,
}

impl<'a, Message: Clone + 'static> SettingsPage<'a, Message> {
    /// The page that `state` is the state of, which sends its [`Action`]s as
    /// `send` makes them. It has no section yet.
    pub fn new(
        state: &'a State,
        send: impl Fn(Action) -> Message + 'a,
        words: &'a PageWords,
    ) -> Self {
        Self {
            state,
            send: Rc::new(send),
            words,
            header: None,
            after_search: None,
            second_column: None,
            sections: Vec::new(),
        }
    }

    /// With `header` over the page.
    pub fn header(mut self, header: PageHeader<'a, Message>) -> Self {
        self.header = Some(header);
        self
    }

    /// With `part` after the search: something the application does with its
    /// settings as a whole.
    pub fn after_search(mut self, part: impl Into<Part<'a, Message>>) -> Self {
        self.after_search = Some(part.into());
        self
    }

    /// With the sections from the one of this id on in the second column, where
    /// there is room for two. A page that is not told has one column in every
    /// room.
    ///
    /// A section with no items is not on the page, and the column then begins at
    /// the next one that has some; where no later one has, or no earlier one,
    /// the page has one column. An id that is no section of the page's, or is the
    /// first's, leaves one column too, narrow beside the navigation, and is a
    /// mistake, which [`View::problems`] reports
    /// ([`Mistake::SecondColumnAtNoGroup`](crate::view::Mistake::SecondColumnAtNoGroup)).
    pub fn second_column_from(mut self, id: impl Into<Name>) -> Self {
        self.second_column = Some(id.into());
        self
    }

    /// With these sections, in this order, after those it has.
    pub fn sections(
        mut self,
        sections: impl IntoIterator<Item = SettingsSection<'a, Message>>,
    ) -> Self {
        self.sections.extend(sections);
        self
    }

    /// The sections that have items, which are all that the page has, and the
    /// one of them that the second column begins at
    /// ([`second_column_from`](Self::second_column_from)). None is a page with
    /// one column; an id that can be no second column's is given on, for the
    /// list to report.
    fn take_sections(&mut self) -> (Vec<SettingsSection<'a, Message>>, Option<Name>) {
        let sections = std::mem::take(&mut self.sections);
        let asked = self.second_column.take();
        let asked_at = sections
            .iter()
            .position(|section| Some(&section.id) == asked.as_ref());
        // Each with its place among all that the page was given
        let (places, there): (Vec<_>, Vec<_>) = (sections.into_iter().enumerate())
            .filter(|(_, section)| !section.items.is_empty())
            .unzip();
        let second = match asked_at {
            None | Some(0) => asked,
            Some(asked_at) => (places.iter().position(|place| *place >= asked_at))
                .filter(|first| *first > 0)
                .and_then(|first| there.get(first))
                .map(|section| section.id.clone()),
        };
        (there, second)
    }

    /// The navigation's entry for `section`, which is as the filter left it.
    fn entry(&self, section: &SettingsSection<'a, Message>) -> NavigationEntry<'a, Message> {
        let words = section.heading.clone();
        let read = Action(Done::ReadSection(section.id.clone()));
        let nothing_here = self.words.no_match_here.as_str();
        let entry = NavigationEntry::new(words, (self.send)(read))
            .disabled((!section.shows_something()).then_some(nothing_here));
        let entry = match &section.icon {
            Some(icon) => entry.icon(Icon::silent(icon.clone())),
            None => entry,
        };
        entry.current(self.state.list.groups_in_view().contains(&section.id))
    }

    /// The search box, the switch that shows changed settings only, and the
    /// application's own part: on one line, or on more where there is no
    /// room.
    ///
    /// The message that turns the switch on has the settings of `sections` that
    /// are changed now.
    fn search(
        &self,
        filter: &Filter,
        sections: &[SettingsSection<'a, Message>],
    ) -> Part<'a, Message> {
        let send = self.send.clone();
        let search = SearchBox::new(
            &self.state.search,
            self.words.search.as_str(),
            move |action| send(Action(Done::Search(action))),
        )
        .id(self.state.search_id.clone());
        let is_on = filter.changed_only.is_some();
        let changed = || sections.iter().flat_map(SettingsSection::changed).collect();
        let turn = |on: bool| (self.send)(Action(Done::ChangedOnly(on.then(changed))));
        let changed_only = self.words.changed_only.as_str();
        let changed = row(
            Kind::GroupRelated,
            [
                Label::new(changed_only).one_line().into(),
                Switch::new(is_on, turn).called(changed_only),
            ],
        );
        let after = self.after_search.clone().map(|part| part.named("after"));
        wrap(
            Kind::GroupRelated,
            [search.named("box"), changed.named("changed")]
                .into_iter()
                .chain(after),
        )
        .named("search")
    }

    /// The sections as the page's one list, a group each.
    fn cards(
        &self,
        sections: impl IntoIterator<Item = SettingsSection<'a, Message>>,
    ) -> List<'a, Message> {
        let send = self.send.clone();
        list(&self.state.list, move |action| {
            send(Action(Done::List(action)))
        })
        .groups(sections.into_iter().map(Group::from))
    }
}

impl<'a, Message: Clone + 'static> From<SettingsPage<'a, Message>> for View<'a, Message> {
    fn from(mut page: SettingsPage<'a, Message>) -> Self {
        let filter = page.state.filter();
        let (sections, second_column) = page.take_sections();
        let sections: Vec<_> = (sections.into_iter())
            .map(|section| {
                section
                    .filtered(&filter)
                    .highlighted(page.state.opened_at.clone())
            })
            .collect();
        // What says that nothing is left, while nothing is.
        let is_something_left = sections.iter().any(SettingsSection::shows_something);
        let nothing = (filter.is_taken_up() && !is_something_left)
            .then(|| Label::new(page.words.no_match.as_str()).named("nothing"));
        let entries: Vec<_> = sections.iter().map(|section| page.entry(section)).collect();
        let search = page.search(&filter, &sections);
        let cards = page.cards(sections);

        // The navigation, in its three arrangements.
        let in_a_row = || entries.iter().map(|entry| entry.clone().in_a_row().into());
        let in_a_list = scroller(column(
            Kind::RowList,
            entries.iter().map(|entry| entry.clone().into()),
        ))
        .wide(measures::SECTIONS)
        .named("sections");
        let wrapped = wrap(Kind::RowList, in_a_row()).grows().named("sections");
        let on_one_line = sideways(row(Kind::RowList, in_a_row())).named("sections");

        // The cards: the list's columns and, where the filter leaves nothing in
        // them, the line that says so under them. The columns are then blank,
        // and as wide as before.
        let with_nothing = |columns: Part<'a, Message>| {
            let all = std::iter::once(columns).chain(nothing.clone());
            column(Kind::GroupSeparate, all)
        };
        let or_nothing = |columns: Part<'a, Message>| {
            if nothing.is_some() {
                with_nothing(columns)
            } else {
                columns
            }
        };
        let scrolled = |columns: Columns| {
            cards
                .in_a_page(columns, or_nothing)
                .ranges_from(CARDS_FLOOR)
                .grows()
                .named("cards")
        };
        let beside = ColumnWidth::between(measures::CARD_BESIDE, measures::CARD);
        let under = ColumnWidth::up_to(measures::CARD);

        // What is round them.
        let header = page
            .header
            .take()
            .map(|header| Part::from(header).named("title"));
        let content = |settings: Part<'a, Message>| {
            let above = header.clone().into_iter().chain([search.clone()]);
            column(Kind::Page, above.chain([settings.named("settings")]))
        };
        let whole = |settings: Part<'a, Message>| content(settings).named("settings-view");
        let at_the_side = |columns: Columns| {
            whole(row(
                Kind::GroupSeparate,
                [in_a_list.clone(), scrolled(columns)],
            ))
        };
        let above = |entries: Part<'a, Message>| {
            whole(column(
                Kind::GroupSeparate,
                [entries, scrolled(under.into())],
            ))
        };
        let two = second_column.map(|second| {
            let width = ColumnWidth::between(measures::CARD_COLUMN, measures::CARD);
            at_the_side(width.in_two(second))
        });
        stages(
            two.into_iter().chain([
                at_the_side(beside.into()),
                above(wrapped.clone()),
                above(on_one_line),
            ]),
            cards
                .in_a_page(under, |columns| {
                    // The list names its columns, so the cards' name is the
                    // column's round them.
                    let cards = with_nothing(columns).named("cards");
                    content(column(Kind::GroupSeparate, [wrapped.clone(), cards]))
                })
                .named("settings-view"),
        )
    }
}

impl<'a, Message: Clone + 'static> From<SettingsPage<'a, Message>>
    for cosmic::Element<'a, Message>
{
    fn from(page: SettingsPage<'a, Message>) -> Self {
        View::from(page).into()
    }
}

#[cfg(test)]
#[path = "settings_page_tests.rs"]
mod tests;
