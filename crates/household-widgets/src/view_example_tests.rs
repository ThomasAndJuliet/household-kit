// SPDX-License-Identifier: GPL-3.0-only

//! A whole Settings page written as an application writes a view, laid
//! out and compared with the drawn one.
//!
//! The page's cards are a list (`view::list`), whose groups are the
//! sections, with the kit's headings and rows (`crate::settings`). A setting
//! whose control is a switch has the
//! kit's switch (`Switch`). The components the page needs and the kit does
//! not have as parts of a view (a dropdown, a set of choices, a search
//! box, a checkbox, a header, the sections list, the chips) are stand-ins
//! of the sizes the specification draws. The page itself is the example's
//! own: the kit has no page component.
//!
//! The page's parts have the specification's names, and its content is
//! the drawn one: the sections, cards and rows of `spec/view-settings.spec`,
//! read when a test runs (`App::drawn`), each heading and each label with
//! the drawn words (`spec::DrawnPart::label`), and each stand-in of the
//! size its part is drawn. The last tests compare the page with each of
//! the five frames the specification draws of it, and the setting row
//! with the six that draw it as it is at rest, in a card and in a panel,
//! and the four that draw it with a preview. The specification also draws
//! the row changed, unlinked, highlighted and searched (`State`); no test
//! compares those, since the kit's row has none of the parts they add (a
//! dot on the label, a second control and a chain).

use super::part_tests::{block, named};
use super::*;
use crate::settings::{SettingRow, SettingsSection};
use crate::spec;
use crate::test_renderer::renderer;
use cosmic::iced::Size;

/// The app's own measures, in one module, as an app keeps them in one
/// file: the only place outside the kit that makes a measure.
mod measures {
    use crate::view::Measure;

    /// The least width of the search box.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const SEARCH: Measure = Measure::named("SEARCH", 240.0);
    /// The least width of each of two columns of cards.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const CARD_COLUMN: Measure = Measure::named("CARD_COLUMN", 480.0);
    /// The least width of one column of cards beside the sections list.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const CARD_BESIDE: Measure = Measure::named("CARD_BESIDE", 660.0);
    /// The card measure: the most a column of cards is given.
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const CARD: Measure = Measure::named("CARD", 720.0);
}

/// The least height of the cards' scroller: what the page keeps of its
/// cards where the room is low, before it goes on to its next stage. It
/// is the page's to say, and comes with the kit's page.
fn cards_floor() -> Extent<High> {
    Extent::lines(4)
}

/// What the page sends: a switch that is pressed asks for its setting,
/// by the setting's number on the page, to be on or off; and the list of
/// cards says what it has to say to its state.
#[derive(Clone, Debug, PartialEq)]
enum Message {
    Set(usize, bool),
    Cards(ListAction),
}

/// A stand-in for the page's header, which is not built: nothing drawn,
/// of the height the header is drawn. Like a header it grows by its own
/// answer, with no word from the view, and it has no width of its own, so
/// it is as wide as the page gives it.
#[derive(Clone, Value)]
struct HeaderStandIn {
    height: LogicalPixels,
}

impl<'a, M: 'a> Leaf<'a, M> for HeaderStandIn {
    fn view(&self, _: Level) -> Element<'a, M> {
        cosmic::widget::Space::new()
            .height(self.height.get())
            .into()
    }

    fn width(&self) -> Width {
        Width::Grows
    }
}

/// How the cards are set out. A column of cards has one of three floors,
/// by where it is: 480 each for two, 660 for one beside the sections list,
/// and none of its own under the chips, where it is squeezed as far as its
/// rows are, and a row's last stage comes down to the label floor.
#[derive(Clone, Copy, PartialEq)]
enum Columns {
    /// Two beside the sections list.
    Two,
    /// One beside the sections list.
    One,
    /// One under the chips, with no floor of its own.
    Under,
}

impl Columns {
    fn width(self) -> ColumnWidth {
        match self {
            Self::Two => ColumnWidth::between(measures::CARD_COLUMN, measures::CARD),
            Self::One => ColumnWidth::between(measures::CARD_BESIDE, measures::CARD),
            Self::Under => ColumnWidth::up_to(measures::CARD),
        }
    }
}

/// What changes a setting, as the specification draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    /// A switch: the kit's own (`Switch`). The specification draws a
    /// switch as a part with no words, of the track's size. It does not
    /// say whether the switch is on; here every one is off.
    Switch,
    /// Anything else (a dropdown, a set of choices, a text box), which
    /// the kit does not have as a part of a view: a stand-in of the size
    /// the first stage draws the control, which shows no words.
    StandIn(Size),
}

impl Control {
    /// The control a part drawn `size` with the words `text` is.
    fn drawn(size: Size, text: &[String]) -> Self {
        let track = Size::new(
            2.0 * crate::spacing::toggle_height(),
            crate::spacing::toggle_height(),
        );
        if text.is_empty() && size == track {
            Self::Switch
        } else {
            Self::StandIn(size)
        }
    }

    /// The control as a part, for the setting of number `id`.
    fn part<'a>(self, id: usize) -> Part<'a, Message> {
        match self {
            Self::Switch => Switch::new(false, Message::Set(id, true)).into(),
            Self::StandIn(size) => block(size.width, size.height).into(),
        }
    }
}

/// One setting as the specification draws it: the words of its label, and
/// its control.
struct Setting {
    /// Its number on the page, from 0, in the order the first stage draws
    /// the settings: what its switch sends.
    id: usize,
    /// The label's title, as drawn.
    title: String,
    /// The label's description, where one is drawn.
    description: Option<String>,
    /// Its control.
    control: Control,
}

/// One section of the page: a heading over a card of setting rows.
struct Section {
    /// Its name in the specification's paths (`terminal-pane`).
    name: String,
    /// Its heading, as drawn (`Terminal pane`).
    heading: String,
    /// The column the first stage draws it in, from 1.
    column: usize,
    rows: Vec<Setting>,
}

/// The sizes the specification draws the parts round the cards that the
/// kit has no component for, each from the frame of the stage that draws
/// it so. A stand-in of such a size proves the layout round it and
/// nothing about itself.
struct Drawn {
    /// The header's height.
    title: f32,
    /// The search box's height.
    search_box: f32,
    /// The group of chips beside the search box.
    changed: Size,
    /// The sections list, as the first stage draws it.
    list: Size,
    /// The chips, wrapped, as the third stage draws them.
    chips: Size,
    /// The chips on one line: as high as the fourth stage draws them,
    /// and as wide as the third does, since the fourth scrolls them.
    chips_on_one_line: Size,
    /// The chips, wrapped, as the last stage draws them in the least
    /// window.
    chips_in_the_least_window: Size,
}

struct App {
    /// The state of the list of cards.
    cards: ListState,
    sections: Vec<Section>,
    drawn: Drawn,
}

/// The rooms the specification draws the page's five stages in.
const ROOMS: [Size; 5] = [
    Size::new(1600.0, 900.0),
    Size::new(1100.0, 860.0),
    Size::new(700.0, 800.0),
    Size::new(360.0, 312.0),
    Size::new(360.0, 180.0),
];

/// The frame that draws the page's `stage` (from 0).
fn frame_of_stage(page: &spec::Page, stage: usize) -> &spec::Frame {
    page.frame(
        Some("settings-view"),
        ROOMS[stage],
        &[("Stage", &(stage + 1).to_string())],
    )
    .expect("the stage's frame")
}

/// The parts of `frame` that stand directly in the part at `parent`.
fn under<'f>(frame: &'f spec::Frame, parent: &str) -> Vec<&'f spec::DrawnPart> {
    frame
        .parts
        .iter()
        .filter(|part| {
            part.path
                .strip_prefix(parent)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|name| !name.contains('/'))
        })
        .collect()
}

/// The last name of a path.
fn local(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The words of the label the part at `path` draws in `frame`.
fn label<'f>(frame: &'f spec::Frame, path: &str) -> spec::LabelText<'f> {
    frame
        .part(path)
        .unwrap_or_else(|| panic!("{path} is drawn"))
        .label()
        .unwrap_or_else(|not| panic!("{not}"))
}

impl App {
    /// The page's content as the specification draws it: the sections,
    /// their cards and their rows from the first stage's frame, where
    /// every one is drawn whole, with their words, and the stand-ins'
    /// sizes. (Every stage's frame draws the same words:
    /// `the_settings_example_has_the_drawn_words`.)
    fn drawn(page: &spec::Page) -> Self {
        let frames: [&spec::Frame; 5] = std::array::from_fn(|stage| frame_of_stage(page, stage));
        let size = |frame: &spec::Frame, path: &str| {
            frame
                .part(path)
                .unwrap_or_else(|| panic!("{path} is drawn"))
                .bounds
                .size()
        };
        let [first, _, third, fourth, last] = frames;
        let columns = "settings-view/settings/cards/columns";
        let mut sections = Vec::new();
        let mut settings = 0;
        for column in 1..=2 {
            for section in under(first, &format!("{columns}/column-{column}")) {
                let rows = under(first, &format!("{}/card", section.path))
                    .iter()
                    .map(|row| {
                        let label = label(first, &format!("{}/label", row.path));
                        let control = first
                            .part(&format!("{}/control", row.path))
                            .unwrap_or_else(|| panic!("{}/control is drawn", row.path));
                        let id = settings;
                        settings += 1;
                        Setting {
                            id,
                            title: label.title.to_owned(),
                            description: label.description.map(str::to_owned),
                            control: Control::drawn(control.bounds.size(), &control.text),
                        }
                    })
                    .collect();
                sections.push(Section {
                    name: local(&section.path).to_owned(),
                    // The one text directly in a section is its heading.
                    heading: label(first, &section.path).title.to_owned(),
                    column,
                    rows,
                });
            }
        }
        let sections_at = "settings-view/settings/sections";
        Self {
            cards: ListState::new(),
            sections,
            drawn: Drawn {
                title: size(first, "settings-view/title").height,
                search_box: size(first, "settings-view/search/box").height,
                changed: size(first, "settings-view/search/changed"),
                list: size(first, sections_at),
                chips: size(third, sections_at),
                chips_on_one_line: Size::new(
                    size(third, sections_at).width,
                    size(fourth, sections_at).height,
                ),
                chips_in_the_least_window: size(last, sections_at),
            },
        }
    }

    /// The paths of the stand-ins in the frame of `stage` (from 0): the
    /// parts whose size is the specification's own, so that their boxes
    /// say nothing about the kit. A switch is the kit's own and is not
    /// among them.
    fn stand_ins(&self, stage: usize) -> Vec<String> {
        let mut paths: Vec<String> = ["title", "search/box", "search/changed", "settings/sections"]
            .iter()
            .map(|path| format!("settings-view/{path}"))
            .collect();
        for section in &self.sections {
            // Two columns in the first stage, and one after it.
            let column = if stage == 0 { section.column } else { 1 };
            for (at, setting) in section.rows.iter().enumerate() {
                if setting.control == Control::Switch {
                    continue;
                }
                paths.push(format!(
                    "settings-view/settings/cards/columns/column-{column}/{}/card/row-{}/control",
                    section.name,
                    at + 1
                ));
            }
        }
        paths
    }
}

/// The sections of the page: a list at the side, or chips.
///
/// The view makes one and asks it for parts in several stages. The parts
/// outlive it, so they cannot borrow from it: each method gives parts that
/// borrow nothing of `&self` (`Part<'a, _>`).
///
/// The list and the chips are stand-ins of the sizes the
/// specification draws. A block does not wrap, so the chips wrapped in the
/// least window are another block than the chips wrapped in the third
/// stage, each as its own frame draws them: under the width the third
/// stage draws them at, the page goes on to the chips on one line, where
/// real chips would wrap further.
struct Sections<'d>(&'d Drawn);

impl Sections<'_> {
    /// The list takes the height it is given (it is drawn as high as what
    /// the window leaves): a scroller over a block of the drawn size.
    fn list<'a>(&self) -> Part<'a, Message> {
        scroller(block(self.0.list.width, self.0.list.height)).named("sections")
    }

    fn chips<'a>(&self) -> Part<'a, Message> {
        block(self.0.chips.width, self.0.chips.height).named("sections")
    }

    /// The chips on one line, which the fourth stage scrolls sideways: the
    /// strip is the part the specification names.
    fn chips_on_one_line<'a>(&self) -> Part<'a, Message> {
        block(
            self.0.chips_on_one_line.width,
            self.0.chips_on_one_line.height,
        )
        .into_part()
    }

    fn chips_in_the_least_window<'a>(&self) -> Part<'a, Message> {
        let chips = self.0.chips_in_the_least_window;
        block(chips.width, chips.height).named("sections")
    }
}

impl App {
    // The Settings page, in its five stages.
    //
    // The names are the specification's: `title`, `search/box`,
    // `search/changed`, `settings/sections`, `settings/cards`, and under the
    // cards `columns/column-1/appearance/card/row-1/label`.
    //
    // The lifetime has a name, `'a`, for the closures below.
    fn settings<'a>(&'a self) -> View<'a, Message> {
        let drawn = &self.drawn;
        // The header is a stand-in of the drawn height, which
        // takes the page's width as the drawn one does.
        let title = HeaderStandIn {
            height: drawn.title.into(),
        }
        .named("title");
        let search = wrap(
            Kind::GroupRelated,
            [
                // The search box is a stand-in of the drawn height, whose
                // own width is its floor.
                block(measures::SEARCH.pixels(), drawn.search_box)
                    .shrinks_to(measures::SEARCH)
                    .grows()
                    .named("box"),
                block(drawn.changed.width, drawn.changed.height).named("changed"),
            ],
        )
        .named("search");
        let sections = Sections(drawn);
        // One list for every stage, so each row is made once.
        let list = self.list();
        // `.grows()` makes the scroller a part, and a part has no
        // `.ranges_from`, so that word is said first.
        let cards = |columns| {
            self.arranged(&list, columns)
                .ranges_from(cards_floor())
                .grows()
                .named("cards")
        };
        // The closure's argument needs its type written, with the
        // view's lifetime by name: `|body: Part<'a, Message>|`. Without
        // the type the closure does not compile, and with `'_` it does not
        // either (a part is invariant in its lifetime).
        // The page's kind gives its inset and its gap: a window of 360
        // leaves the cards 312.
        // The page's content and its name are two steps, since
        // the last stage names the scroller round the content.
        let content =
            |body: Part<'a, Message>| column(Kind::Page, [title.clone(), search.clone(), body]);
        let page = |body: Part<'a, Message>| content(body).named("settings-view");
        let beside = |columns| {
            row(
                Kind::GroupSeparate,
                [sections.list().fixed(), cards(columns)],
            )
            .named("settings")
        };
        let under = |chips: Part<'a, Message>| {
            column(Kind::GroupSeparate, [chips, cards(Columns::Under)]).named("settings")
        };
        stages(
            [
                page(beside(Columns::Two)),
                page(beside(Columns::One)),
                page(under(sections.chips())),
                // The strip is named, as the part the
                // specification draws scrolling.
                page(under(
                    sideways(sections.chips_on_one_line()).named("sections"),
                )),
            ],
            // The last stage is not the third in a scroller: that would
            // put the cards' own scroller inside the page's, and a
            // scroller in a scroller has no height to range in. The page is
            // in the cards' scroller instead, which is the part named for the
            // view: it is what has the window's box.
            list.in_a_page(Columns::Under.width(), |columns| {
                content(
                    column(
                        Kind::GroupSeparate,
                        [
                            sections.chips_in_the_least_window(),
                            column(Kind::GroupSeparate, [columns]).named("cards"),
                        ],
                    )
                    .named("settings"),
                )
            })
            .named("settings-view"),
        )
    }

    /// The list of cards: each section a group, with its heading, its card
    /// and its rows. A row is known by its setting's number, and is named as
    /// the specification names it, by its place in its card (`row-1`), where
    /// an application lets the key be the name.
    fn list(&self) -> List<'_, Message> {
        list(&self.cards, Message::Cards).groups(self.sections.iter().map(|section| {
            Group::new(Kind::SettingsSection, section.name.clone())
                .heading(crate::settings::heading(
                    section.heading.as_str(),
                    &SearchWords::default(),
                ))
                .framed(Kind::SettingsCard, "card")
                .items(
                    section.rows.iter().zip(1..),
                    |(setting, _)| format!("setting-{}", setting.id),
                    |(setting, at)| {
                        self.row(setting)
                            .in_place(crate::settings::Place::Card)
                            .named(format!("row-{at}"))
                    },
                )
        }))
    }

    /// The cards `list` holds, in `columns`, in a scroller. The columns, the
    /// groups and the rows are named as the specification names them:
    /// `columns/column-1/appearance/card/row-1`.
    fn arranged<'a>(
        &self,
        list: &List<'a, Message>,
        columns: Columns,
    ) -> Scroller<'a, Message, High> {
        match columns {
            Columns::Two => {
                // The section the first stage draws at the top of its second
                // column.
                let second = self.sections.iter().find(|section| section.column == 2);
                let second = second.expect("a second column is drawn").name.clone();
                list.in_two_columns(second, columns.width())
            }
            Columns::One | Columns::Under => list.in_one_column(columns.width()),
        }
    }

    /// The page's cards alone, in `columns`, in a scroller.
    fn cards(&self, columns: Columns) -> Scroller<'_, Message, High> {
        self.arranged(&self.list(), columns)
    }

    /// A setting's row, to be put in a card.
    fn row<'a>(&self, setting: &'a Setting) -> SettingRow<'a, Message> {
        let row = SettingRow::new(setting.title.as_str(), setting.control.part(setting.id));
        match &setting.description {
            Some(description) => row.description(description.as_str()),
            None => row,
        }
    }
}

/// The Settings page of the specification.
fn settings_page() -> spec::Page {
    spec::Page::read(spec::pages::SETTINGS).expect("the page reads")
}

fn app() -> App {
    App::drawn(&settings_page())
}

// The example's words are the drawn ones: each section's heading, and
// each row's title and description, are the texts of the part that draws
// them.
#[test]
fn the_settings_example_has_the_drawn_words() {
    let app = app();
    let words = |section: &Section| {
        (
            section.heading.clone(),
            section
                .rows
                .iter()
                .map(|row| (row.title.clone(), row.description.clone()))
                .collect::<Vec<_>>(),
        )
    };
    let (heading, rows) = words(&app.sections[0]);
    assert_eq!(heading, "Appearance");
    assert_eq!(
        rows[0],
        (
            "Theme".to_owned(),
            Some("Light or dark, or as the system is.".to_owned())
        )
    );
    // A row with a title alone has no description.
    assert!(
        app.sections
            .iter()
            .flat_map(|section| &section.rows)
            .any(|row| row.description.is_none())
    );
    // A heading is the drawn text and not the part's name.
    let pane = app
        .sections
        .iter()
        .find(|section| section.name == "terminal-pane")
        .expect("the section is drawn");
    assert_eq!(pane.heading, "Terminal pane");
    assert_eq!(app.sections.len(), 10);
    assert_eq!(
        app.sections
            .iter()
            .map(|section| section.rows.len())
            .sum::<usize>(),
        28
    );

    // Every stage's frame draws the page with the same words, so the
    // words of the first, where every row is drawn whole, are the page's.
    let page = settings_page();
    let texts = |stage: usize| -> Vec<(String, Vec<String>)> {
        let mut texts: Vec<(String, Vec<String>)> = frame_of_stage(&page, stage)
            .parts
            .iter()
            .filter(|part| !part.text.is_empty())
            // The first stage has two columns of cards and the others one.
            .map(|part| {
                (
                    part.path.replace("/column-2/", "/column-1/"),
                    part.text.clone(),
                )
            })
            .collect();
        texts.sort();
        texts
    };
    // The title, the search box, its checkbox and the sections list; ten
    // headings; 28 labels; and the 17 controls that show words.
    assert_eq!(texts(0).len(), 4 + 10 + 28 + 17);
    for stage in 1..5 {
        assert!(texts(stage) == texts(0), "stage {}", stage + 1);
    }
}

// The header's stand-in says of its width what a header says: it grows,
// as the specification's `title` does (`share=grows`), by its own answer
// and with no word from the view.
#[test]
fn the_headers_stand_in_grows_as_a_header_does() {
    let renderer = renderer();
    let app = app();
    let shown = app.settings().shown(&renderer, ROOMS[0]);
    let title = shown
        .parts()
        .into_iter()
        .find(|part| part.path == "settings-view/title")
        .expect("the title is named");
    assert_eq!(title.words.width, Some(Width::Grows));
    assert_eq!(title.bounds.width, ROOMS[0].width - 48.0);
}

// The page chooses its stage from the room, with no width written in the
// view: every room at which the stage changes is a sum of named measures,
// kinds' spaces and the stand-ins' drawn sizes, worked out here and then
// asserted to the pixel.
#[test]
fn the_settings_page_chooses_its_stage_from_the_room() {
    let renderer = renderer();
    let app = app();
    let stage_in = |width: f32, height: f32| {
        app.settings()
            .shown(&renderer, Size::new(width, height))
            .stage()
    };
    let page = Kind::Page.inset();
    let page = page.left + page.right;
    let between = Kind::GroupSeparate.gap();
    let drawn = &app.drawn;
    let sections = drawn.list.width;
    let card_column = measures::CARD_COLUMN.pixels();

    // The content is real: a column of cards prefers more than both
    // floors, so each floor is the measure and not the content's width
    // ("a floor is never more than what the part prefers").
    let cards: crate::layout::Child<'_, Message> = app.cards(Columns::Under).into_part().into();
    let preferred = cards.query(Level::Preferred, &renderer).preferred.width;
    assert!(preferred >= measures::CARD_BESIDE.pixels(), "{preferred}");

    // Two columns exactly when each can have CARD_COLUMN: the page's
    // inset, the sections list, and two columns with the gaps between.
    let two = page + sections + between + card_column + between + card_column;
    assert_eq!(two, 1276.0);
    assert_eq!(stage_in(two, 860.0), Some(0));
    assert_eq!(stage_in(two - 1.0, 860.0), Some(1));
    // One column beside the list exactly while it can have CARD_BESIDE.
    let one = page + sections + between + measures::CARD_BESIDE.pixels();
    assert_eq!(one, 952.0);
    assert_eq!(stage_in(one, 860.0), Some(1));
    assert_eq!(stage_in(one - 1.0, 860.0), Some(2));

    // Under that the chips are above one column of cards. Their stand-in
    // is a block as wide as the third stage draws them and does not wrap:
    // the third stage is chosen down to that width, and a pixel under it
    // the page goes on to the chips on one line. (Real chips wrap, and
    // the third stage is then chosen down to the least window's width,
    // where the specification draws them four lines high.)
    let wrapped = page + drawn.chips.width;
    assert_eq!(wrapped, 700.0);
    assert_eq!(stage_in(wrapped, 800.0), Some(2));
    assert_eq!(stage_in(wrapped - 1.0, 800.0), Some(3));
    assert_eq!(stage_in(360.0, 800.0), Some(3));
    // The specification draws the fourth stage at 360 by 312, and that
    // room chooses it.
    assert_eq!(stage_in(360.0, 312.0), Some(3));
    // In the lowest one, 180, nothing but the last stage fits: the whole
    // page in one scroller.
    assert_eq!(stage_in(360.0, 180.0), Some(4));
    // By height, at 700 wide, where the search group is on one line. The
    // page needs its title, the search group, the chips and the cards'
    // floor, with the gaps between.
    let gap = Kind::Page.gap();
    let floor = cards_floor().pixels();
    let above = drawn.title + gap + drawn.search_box + gap;
    let chips_on_one_line = above + drawn.chips_on_one_line.height + between + floor;
    let chips_wrapped = above + drawn.chips.height + between + floor;
    // The chips are wrapped while the cards keep their floor under them.
    assert_eq!(stage_in(700.0, chips_wrapped), Some(2));
    // A pixel lower the chips go on one line that scrolls sideways.
    assert_eq!(stage_in(700.0, chips_wrapped - 1.0), Some(3));
    assert_eq!(stage_in(700.0, chips_on_one_line), Some(3));
    // And a pixel lower than that the whole page scrolls.
    assert_eq!(stage_in(700.0, chips_on_one_line - 1.0), Some(4));

    // The parts that are built come down to 288, each in the page's inset
    // (24 + .. + 24):
    // - the search box's floor, SEARCH, 240;
    // - a card at its narrowest, 24 + LABEL + 24 = 208: a setting row's
    //   inset at each side of a label at its floor. The card has no inset
    //   of its own.
    // So the search box's floor is the page's. The fourth stage, whose
    // chips scroll sideways, is as narrow as that where the room is high
    // enough for it. Narrower, no stage fits, and the page shows its last
    // all the same, in a scroller of its own.
    let least = page + measures::SEARCH.pixels();
    let row = Kind::SettingRow.inset();
    let card = row.left + measure::LABEL.pixels() + row.right;
    assert_eq!(card, 208.0);
    assert!(page + card < least);
    assert_eq!(least, 288.0);
    assert_eq!(stage_in(least, 800.0), Some(3));
    assert_eq!(stage_in(least - 1.0, 800.0), Some(4));
    let view = app.settings();
    assert!(!view.shown(&renderer, Size::new(least, 800.0)).scrolled());
    assert!(
        view.shown(&renderer, Size::new(least - 1.0, 800.0))
            .scrolled()
    );
    // The last stage is wider at its least: the stand-in for its chips is
    // a block as wide as the least window draws them, so the last stage's
    // least width is the least window's, 360. (Real chips wrap to one a
    // line, and the last stage comes down to 288 as the fourth does.)
    let last = page + drawn.chips_in_the_least_window.width;
    assert_eq!(last, 360.0);
    assert_eq!(stage_in(last, 180.0), Some(4));
    assert_eq!(stage_in(last - 1.0, 180.0), Some(4));
    assert!(!view.shown(&renderer, Size::new(last, 180.0)).scrolled());
    assert!(
        view.shown(&renderer, Size::new(last - 1.0, 180.0))
            .scrolled()
    );
    // An app's view gives iced an element.
    let _element: Element<'_, Message> = app.settings().into();
}

// At 360 wide the column of cards has no floor of its own: it has the 312
// the page's inset leaves, and each setting row in it is in its last
// stage or the one before, by its own room.
#[test]
fn the_cards_under_the_chips_have_what_the_page_leaves() {
    let app = app();
    let cards = app.cards(Columns::Under).into_part();
    let child: crate::layout::Child<'_, Message> = cards.into();
    let renderer = renderer();
    // Its least width is a label at its floor in a setting row: the row
    // kind's inset at each side, 24. A card has no inset of its own.
    let side = Kind::SettingRow.inset().left;
    assert_eq!(side, 24.0);
    assert_eq!(
        child.query(Level::Preferred, &renderer).minimum.width,
        side + measure::LABEL.pixels() + side
    );
    let page = Kind::Page.inset();
    assert_eq!(360.0 - page.left - page.right, 312.0);
    assert!(
        child
            .query_at(Level::Preferred, &renderer, Size::new(312.0, f32::INFINITY))
            .is_ok()
    );
}

// One column of cards is never wider than the card measure, in a scroller
// as wide as a wide window, and is centred in what is left. Two columns
// at the measure stand together in the middle, the gap between them
// unchanged.
#[test]
fn columns_of_cards_at_the_card_measure_are_centred_in_what_is_left() {
    // A page for each room, whose cards nobody has scrolled yet.
    let (under, one, two, narrower) = (app(), app(), app(), app());
    let renderer = renderer();
    let cards: Part<'_, Message> = column(
        Kind::GroupSeparate,
        [under.cards(Columns::Under).grows().named("cards")],
    );
    let found = super::part_tests::part_boxes(
        &cards,
        Level::Preferred,
        &renderer,
        Size::new(1400.0, 600.0),
    );
    assert_eq!(named(&found, "cards").width, 1400.0);
    let card = measures::CARD.pixels();
    assert_eq!(card, 720.0);
    assert_eq!(named(&found, "cards/columns/column-1").width, card);
    assert_eq!(named(&found, "cards/columns/column-1").x, 340.0);
    // The one column beside the sections list, the same.
    let beside: Part<'_, Message> = column(
        Kind::GroupSeparate,
        [one.cards(Columns::One).grows().named("cards")],
    );
    let found = super::part_tests::part_boxes(
        &beside,
        Level::Preferred,
        &renderer,
        Size::new(1400.0, 600.0),
    );
    assert_eq!(
        (
            named(&found, "cards/columns/column-1").x,
            named(&found, "cards/columns/column-1").width
        ),
        (340.0, card)
    );
    // Two columns in 2000: 2000 - 720 - 24 - 720 = 536 left over, half
    // before the first and half after the second.
    let gap = Kind::GroupSeparate.gap();
    let in_two = |app: &App, room: Size| {
        let cards = app.cards(Columns::Two).grows().named("cards");
        super::part_tests::part_boxes(
            &column(Kind::GroupSeparate, [cards]),
            Level::Preferred,
            &renderer,
            room,
        )
    };
    let found = in_two(&two, Size::new(2000.0, 600.0));
    let (first, second) = (
        named(&found, "cards/columns/column-1"),
        named(&found, "cards/columns/column-2"),
    );
    assert_eq!((first.x, first.width), (268.0, card));
    assert_eq!((second.x, second.width), (268.0 + card + gap, card));
    assert_eq!(second.x + second.width, 2000.0 - 268.0);
    // While the columns are below the measure they fill the scroller, and
    // the word changes nothing.
    let found = in_two(&narrower, Size::new(1200.0, 600.0));
    assert_eq!(named(&found, "cards/columns/column-1").x, 0.0);
    assert_eq!(
        named(&found, "cards/columns/column-2").x + named(&found, "cards/columns/column-2").width,
        1200.0
    );
}

// The Settings page in each room a stage is drawn in: none of the
// mistakes a view can hold quietly. (Its setting rows with a switch never
// use their last stage, which is the row's business and not the page's:
// `every_stage_of_the_setting_row_is_chosen_for_some_content`.)
#[test]
fn the_settings_page_has_no_problems() {
    let renderer = renderer();
    let app = app();
    for room in [
        Size::new(1600.0, 900.0),
        Size::new(1100.0, 860.0),
        Size::new(700.0, 800.0),
        Size::new(700.0, 240.0),
        Size::new(400.0, 180.0),
        // The least window, in which the last stage is exactly as wide
        // as it can be made. Its scroller scrolls down, so its width is
        // its content's and no floor of its own.
        Size::new(360.0, 180.0),
    ] {
        let found: Vec<_> = app
            .settings()
            .problems(&renderer, room)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(found.is_empty(), "in {room:?}: {found:#?}");
    }
}

// What the check costs. It lays the view out, which plans each stage once
// up to the one shown, and measures each stage's own lists, caps and
// scrollers. What a scroller scrolls is in the stage's plan, so nothing
// is planned to read it. All of that is one pass
// (`ResponsiveLevels::checked` opens it), in which each different question
// about a leaf's size is put to its view once. Without the pass this page
// asks its views many times over; with it, each different question once,
// in each of the five rooms, wide and low.
#[test]
fn the_problems_check_asks_each_question_once() {
    let renderer = renderer();
    let app = app();
    for room in [
        Size::new(1600.0, 900.0),
        Size::new(1100.0, 860.0),
        Size::new(700.0, 800.0),
        Size::new(700.0, 240.0),
        Size::new(400.0, 180.0),
    ] {
        // Nothing kept from the room before: every question is asked.
        crate::layout::drop_kept();
        crate::layout::measurements_taken();
        let found = app.settings().problems(&renderer, room);
        assert_eq!(found, [], "{room:?}");
        let (asked, different) = crate::layout::measurements_taken();
        assert!(asked > 0, "{room:?}");
        assert_eq!(asked, different, "{room:?}");
    }
}

// A layout is paid for once. What each leaf of the page answers is kept
// under the leaf's value, so a second layout of the page in the same room
// puts no question to any view: not to a label, a switch or a stand-in,
// and not to the part that holds a row's least height.
#[test]
fn a_second_layout_of_the_settings_page_asks_no_view() {
    let renderer = renderer();
    let app = app();
    for room in [
        Size::new(1600.0, 900.0),
        Size::new(1100.0, 860.0),
        Size::new(700.0, 800.0),
        Size::new(700.0, 240.0),
        Size::new(360.0, 180.0),
        Size::new(280.0, 180.0),
    ] {
        // Nothing kept from the room before: the first layout asks.
        crate::layout::drop_kept();
        crate::layout::measurements_taken();
        let _ = app.settings().shown(&renderer, room);
        let (first, _) = crate::layout::measurements_taken();
        assert!(first > 0, "{room:?}");
        let _ = app.settings().shown(&renderer, room);
        assert_eq!(crate::layout::measurements_taken(), (0, 0), "{room:?}");
    }
}

// While the app runs, nothing is blank: in any room, down to one pixel by
// one, the page shows a stage, with named parts in it, each with a box of
// finite size, and what is laid out begins with the view's own box, which
// is the room. Below the least room the last stage is the one shown, in
// a scroller of the view's own; from it up, nothing is scrolled so. The
// rooms are drawn from a fixed sequence,
// so a failure names a room that fails again; a layout that looped would
// not end, and one that panicked would fail here.
#[test]
fn the_settings_page_shows_something_in_every_room() {
    let renderer = renderer();
    let app = app();
    let page = Kind::Page.inset();
    // Under `least` no stage fits. From `last` up the last stage does, in
    // any room high enough; between the two only the fourth stage does,
    // where the room is high enough for it
    // (`the_settings_page_chooses_its_stage_from_the_room`).
    let least = page.left + page.right + measures::SEARCH.pixels();
    let last = page.left + page.right + app.drawn.chips_in_the_least_window.width;
    // A linear congruential sequence (Knuth's multiplier): the same rooms
    // in every run.
    let mut state: u64 = 0x2026_1222;
    let mut next = |most: f32| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // Half the rooms are small, where the stages give way and the
        // last is scrolled.
        #[allow(clippy::cast_precision_loss)]
        let unit = ((state >> 40) % 10_000) as f32 / 10_000.0;
        (1.0 + unit * unit * (most - 1.0)).floor()
    };
    let mut rooms = vec![
        Size::new(1.0, 1.0),
        Size::new(1.0, 2000.0),
        Size::new(2400.0, 1.0),
        Size::new(least, 1.0),
        Size::new(least - 1.0, 600.0),
    ];
    for _ in 0..25 {
        rooms.push(Size::new(next(2400.0), next(1400.0)));
    }
    let mut scrolled = 0;
    for room in rooms {
        let view = app.settings();
        let shown = view.shown(&renderer, room);
        let drawn = super::part_tests::drawn_in(view, &renderer, room);
        assert!(shown.stage().is_some(), "{room:?}");
        assert_eq!(
            drawn.first().map(cosmic::iced::Rectangle::size),
            Some(room),
            "{room:?}"
        );
        assert!(drawn.len() > 1, "{room:?}");
        let named = shown.boxes();
        assert!(!named.is_empty(), "{room:?}");
        for (name, bounds) in &named {
            assert!(
                bounds.width.is_finite() && bounds.height.is_finite(),
                "{room:?} {name} {bounds:?}"
            );
        }
        // The last stage scrolls down, from a floor of one line: 180 is
        // high enough at its least width, and so at every width from
        // there.
        if room.width < least {
            assert!(shown.scrolled(), "{room:?}");
        } else if room.width >= last && room.height >= 180.0 {
            assert!(!shown.scrolled(), "{room:?}");
        }
        if shown.scrolled() {
            assert_eq!(shown.stage(), Some(4), "{room:?}");
            scrolled += 1;
        }
    }
    // The sequence reaches both sides of the least room.
    assert!(scrolled > 3 && scrolled < 25, "{scrolled}");
}

// The page and the setting row against the specification: one test for
// each frame `spec/view-settings.spec` draws of them. A test prints the
// frame, every stand-in by its path, and every difference as one line,
// and fails while there is a difference.
//
// They are ignored until each group of differences is ruled on: the list
// they print is the work list, not a failure of the build.

/// Prints what a frame's test found, and fails where there are differences.
fn report(frame: &spec::Frame, stand_ins: &[String], differences: &[spec::Difference]) {
    let pairs = |pairs: &[(String, String)]| {
        pairs
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    println!(
        "frame: {} {}x{} stage {:?} [{}]",
        frame.path.as_deref().unwrap_or("-"),
        frame.room.width,
        frame.room.height,
        frame.stage,
        pairs(&frame.variant),
    );
    println!("parts in the frame: {}", frame.parts.len());
    for path in stand_ins {
        println!("stand-in: {path}");
    }
    for difference in differences {
        println!("difference: {difference}");
    }
    assert!(
        differences.is_empty(),
        "{} differences from the frame",
        differences.len()
    );
}

/// The Settings page in the room of the frame that draws `stage` (from
/// 0), against that frame.
fn the_page_against_its_frame(stage: usize) {
    let page = settings_page();
    let frame = frame_of_stage(&page, stage);
    let app = App::drawn(&page);
    let renderer = renderer();
    let shown = app.settings().shown(&renderer, frame.room);
    report(frame, &app.stand_ins(stage), &spec::compare(&shown, frame));
}

/// The setting row against the frame that draws its `stage` (from 1) in
/// `place`. The row has the words that frame draws in its label, and the
/// control the first stage draws in that place, as a stand-in: the row is
/// drawn with a set of three choices, which the kit does not have as a
/// part of a view.
///
/// The row is an own root: it chooses among its three stages itself, by
/// the width it is given, inside a view of one stage.
fn the_row_against_its_frame(stage: usize, place: &str) {
    /// The rooms the specification draws the row's three stages in.
    const ROOMS: [Size; 3] = [
        Size::new(520.0, 76.0),
        Size::new(340.0, 92.0),
        Size::new(240.0, 110.0),
    ];
    let page = settings_page();
    let of = |stage: usize| {
        let room = ROOMS[stage - 1];
        page.frame(
            Some("setting-row"),
            room,
            &[("Stage", &stage.to_string()), ("Place", place)],
        )
        .expect("the row's frame")
    };
    let (first, frame) = (of(1), of(stage));
    let drawn = |path: &str| first.part(path).expect("the part is drawn").bounds;
    let control = drawn("setting-row/control");
    let label = label(frame, "setting-row/label");
    let row = SettingRow::new(label.title, block(control.width, control.height));
    let row = match label.description {
        Some(description) => row.description(description),
        None => row,
    };
    // The place: what a row's holder gives it.
    let Some(place) = crate::settings::Place::named(place) else {
        panic!("a place the specification does not draw: {place}");
    };
    let view: View<'_, Message> = stages(
        Vec::<Part<'_, Message>>::new(),
        row.in_place(place).named("setting-row"),
    );
    let renderer = renderer();
    let shown = view.shown(&renderer, frame.room);
    report(
        frame,
        &["setting-row/control".to_owned()],
        &spec::compare(&shown, frame),
    );
}

/// The row of a changed setting against the frame that draws its `stage`
/// (from 1): the dot after the title, and what is round it.
fn the_changed_row_against_its_frame(stage: usize, room: Size) {
    let page = settings_page();
    let number = stage.to_string();
    let with = [("Stage", &*number), ("Place", "Card"), ("State", "Changed")];
    let frame = page.frame(Some("setting-row"), room, &with);
    let frame = frame.expect("the row's frame");
    let control = frame
        .part("setting-row/control")
        .expect("it is drawn")
        .bounds;
    let words = crate::settings::tests::reset_words();
    let label = label(frame, "setting-row/label");
    let row = SettingRow::new(label.title, block(control.width, control.height))
        .description(label.description.expect("it is drawn"))
        .changed(true, Message::Set(0, false), &words);
    let view: View<'_, Message> = stages(
        Vec::<Part<'_, Message>>::new(),
        row.in_place(crate::settings::Place::Card)
            .named("setting-row"),
    );
    let shown = view.shown(&renderer(), frame.room);
    let stand_in = ["setting-row/control".to_owned()];
    report(frame, &stand_in, &spec::compare(&shown, frame));
}

/// The four frames the specification draws of a setting row with a
/// preview in a card (`State=Preview`), in the order of their stages.
fn preview_frames(page: &spec::Page) -> [&spec::Frame; 4] {
    /// The rooms the four stages are drawn in.
    const ROOMS: [Size; 4] = [
        Size::new(520.0, 122.0),
        Size::new(340.0, 226.0),
        Size::new(240.0, 260.0),
        Size::new(216.0, 278.0),
    ];
    std::array::from_fn(|at| {
        page.frame(
            Some("setting-row"),
            ROOMS[at],
            &[
                ("Stage", &(at + 1).to_string()),
                ("Place", "Card"),
                ("State", "Preview"),
            ],
        )
        .expect("the row's frame")
    })
}

/// The row a frame of [`preview_frames`] draws, in a card: the words the
/// frame draws in its label, a switch, which is what the frames draw as
/// its control, and `sample` as its preview.
fn row_with_a_preview<'a>(frame: &'a spec::Frame, sample: Part<'a, Message>) -> Part<'a, Message> {
    let label = label(frame, "setting-row/label");
    let row =
        SettingRow::new(label.title, Switch::new(false, Message::Set(0, true))).preview(sample);
    let row = match label.description {
        Some(description) => row.description(description),
        None => row,
    };
    row.in_place(crate::settings::Place::Card)
        .named("setting-row")
}

/// The setting row with a preview against the frame that draws its
/// `stage` (from 1). Its preview is a stand-in of the size the first
/// stage draws the sample (180 by 106): the kit has no sample as a part
/// of a view.
fn the_row_with_a_preview_against_its_frame(stage: usize) {
    let page = settings_page();
    let frames = preview_frames(&page);
    let (first, frame) = (frames[0], frames[stage - 1]);
    let sample = first
        .part("setting-row/preview")
        .expect("the sample is drawn")
        .bounds;
    let view: View<'_, Message> = stages(
        Vec::<Part<'_, Message>>::new(),
        row_with_a_preview(frame, block(sample.width, sample.height).into()),
    );
    let renderer = renderer();
    let shown = view.shown(&renderer, frame.room);
    report(
        frame,
        &["setting-row/preview".to_owned()],
        &spec::compare(&shown, frame),
    );
}

/// A sample for the pictures: a box of the size the specification draws
/// a preview, with the words it draws in it, in the toolkit's card. The
/// frame tests use a block, which is the same size and draws nothing; a
/// person looking at a picture needs to see where the preview is.
#[derive(Clone, Debug, Value)]
struct Sample {
    words: String,
    width: crate::view::LogicalPixels,
    height: crate::view::LogicalPixels,
}

impl<'a, M: 'a> Leaf<'a, M> for Sample {
    fn view(&self, _: Level) -> Element<'a, M> {
        cosmic::widget::container(TextStyle::Interface.text(self.words.clone()))
            .padding(crate::spacing::SPACE_XXS)
            .width(self.width.get())
            .height(self.height.get())
            .class(cosmic::theme::Container::Card)
            .into()
    }
}

// The page's stage is held to its plan in nine rooms, which between them
// show each of its five stages, the last also scrolled by the view, as
// the layout's own tests hold a rendering (`layout::renderings_tests`).
#[test]
fn the_settings_page_is_rendered_as_its_plan_says_in_nine_rooms() {
    use crate::layout::renderings_tests::{Tally, compare_shown};
    let renderer = renderer();
    let page = settings_page();
    let mut tally = Tally::default();
    let rooms = [
        (1600.0, 900.0, 0, false),
        (1100.0, 860.0, 1, false),
        (700.0, 800.0, 2, false),
        (600.0, 800.0, 3, false),
        (500.0, 800.0, 3, false),
        (420.0, 800.0, 3, false),
        (700.0, 240.0, 4, false),
        (360.0, 180.0, 4, false),
        (280.0, 180.0, 4, true),
    ];
    for (width, height, stage, scrolled) in rooms {
        let room = Size::new(width, height);
        // A page of its own, whose cards nobody has scrolled yet.
        let app = App::drawn(&page);
        let shown = app.settings().shown(&renderer, room);
        assert_eq!((shown.stage(), shown.scrolled()), (Some(stage), scrolled));
        compare_shown(
            &format!("the settings page in {width} by {height}"),
            &shown,
            6,
            &mut tally,
        );
    }
    println!("PLAN settings: {tally:?}");
    assert_eq!(tally.outside, Vec::<String>::new());
    assert_eq!(tally.renderings, 9);
    // Every count is held. The page publishes no region of those tests,
    // so nothing that is published is compared. Each of the page's
    // scrollers is told as its plan says, before and after it is
    // scrolled, in each of the two listenings: 16 scrollers. The cards'
    // and the sections' in the first two rooms; the cards' in the third;
    // the cards' and the chips' strip in the next three; and in each of
    // the last three the page's own, and in the two narrowest also the
    // strip of the one control that is wider than a row has room for
    // (275 in the 264 that a card of 312 leaves inside the row's inset).
    assert_eq!(
        (tally.planned, tally.in_order, tally.scrollers),
        ([0; 4], 0, [32, 0])
    );
    // Every scroller of the page is named, so each keeps its reading
    // position under a name and not by its place in the tree: 16 names
    // in the nine rooms. Every setting row is an item of its card, which
    // keeps what is in it under its name as its neighbours come and go:
    // 28 rows in each room, 252. No two widgets of a rendering have one
    // name.
    assert_eq!(tally.kept, [16 + 9 * 28, 0]);
    // What the page's own content tells an operation of itself. 198
    // things that can be focused: the 11 switches, in each room in each
    // of the two listenings. And 882 texts, 49 in each room in each
    // listening. Nothing of the page can be typed in: its search box is a
    // stand-in.
    assert_eq!(tally.native, [11 * 9 * 2, 0, 882, 0]);
    // At 610 points nothing answers the pointer, and three are on a
    // scrollbar. At 341 the pointer is over a leaf, which answers as the
    // leaf's own view answers laid out by itself, at the same place in
    // its box: the shape it gives the pointer, and what a click sends. A
    // switch is the one part of the page that sends anything, and the
    // clicks that fell on a switch sent 21 messages between them, so an
    // event does reach a leaf through the page.
    assert_eq!((tally.pointed, tally.sent), ([0, 610, 3, 341, 0, 0], 21));
    // The wheel is turned over the middle of each of the 16 scrollers:
    // 13 were scrolled and moved back, each alone, and three were at
    // their start and nothing moved. No scroller of the page is inside
    // another.
    assert_eq!((tally.wheel, tally.wheeled), ([13, 3, 0, 0], 13));
    // Every part's box is the box of a node that was laid out, to the
    // last bit: 1,280 of them. And 360 leaves, 40 in each room, whose
    // view is smaller than the box, as their plan allows: the 28 labels
    // and the 10 headings, whose words do not fill the width they are
    // given, and the stand-ins of the header and of the search box.
    assert_eq!(tally.boxes, [1280, 40 * 9, 0, 0]);
}

#[test]
#[ignore = "missing: the page's title, its filter of changed settings and its list of sections are stand-ins with no kind, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_first_stage_is_drawn() {
    the_page_against_its_frame(0);
}

#[test]
#[ignore = "missing: the page's title, its filter of changed settings and its list of sections are stand-ins with no kind, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_second_stage_is_drawn() {
    the_page_against_its_frame(1);
}

#[test]
#[ignore = "missing: the page's title, its filter of changed settings and its list of sections are stand-ins with no kind, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_third_stage_is_drawn() {
    the_page_against_its_frame(2);
}

#[test]
#[ignore = "missing: the page's title, its filter of changed settings and its list of sections are stand-ins with no kind, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_fourth_stage_is_drawn() {
    the_page_against_its_frame(3);
}

#[test]
#[ignore = "missing: the page's title, its filter of changed settings and its list of sections are stand-ins with no kind, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_last_stage_is_drawn() {
    the_page_against_its_frame(4);
}

#[test]
fn the_setting_row_in_a_card_is_as_its_first_stage_is_drawn() {
    the_row_against_its_frame(1, "Card");
}

#[test]
fn the_setting_row_in_a_card_is_as_its_second_stage_is_drawn() {
    the_row_against_its_frame(2, "Card");
}

#[test]
fn the_setting_row_in_a_card_is_as_its_last_stage_is_drawn() {
    the_row_against_its_frame(3, "Card");
}

#[test]
fn a_changed_settings_row_is_as_its_first_stage_is_drawn() {
    the_changed_row_against_its_frame(1, Size::new(520.0, 76.0));
}

#[test]
fn a_changed_settings_row_is_as_its_second_stage_is_drawn() {
    the_changed_row_against_its_frame(2, Size::new(340.0, 92.0));
}

#[test]
fn the_setting_row_in_a_panel_is_as_its_first_stage_is_drawn() {
    the_row_against_its_frame(1, "Panel");
}

#[test]
fn the_setting_row_in_a_panel_is_as_its_second_stage_is_drawn() {
    the_row_against_its_frame(2, "Panel");
}

#[test]
fn the_setting_row_in_a_panel_is_as_its_last_stage_is_drawn() {
    the_row_against_its_frame(3, "Panel");
}

#[test]
fn the_setting_row_with_a_preview_is_as_its_first_stage_is_drawn() {
    the_row_with_a_preview_against_its_frame(1);
}

#[test]
fn the_setting_row_with_a_preview_is_as_its_second_stage_is_drawn() {
    the_row_with_a_preview_against_its_frame(2);
}

#[test]
fn the_setting_row_with_a_preview_is_as_its_third_stage_is_drawn() {
    the_row_with_a_preview_against_its_frame(3);
}

#[test]
fn the_setting_row_with_a_preview_is_as_its_last_stage_is_drawn() {
    the_row_with_a_preview_against_its_frame(4);
}

// Pictures of the example for a person to look at, as `evidence_tests.rs`
// draws the shared controls: the Settings page in each of the five rooms
// the specification draws it in, and a section of three setting rows,
// with a label alone, with a description, and with a description that
// wraps. The stand-ins draw nothing, so what shows of a row with one is
// its label and where it stands; a row with a switch shows its switch. Written as
// PPM files to the directory named by `HOUSEHOLD_EVIDENCE_DIR`; it asserts
// nothing.
#[test]
#[ignore = "writes pictures for a person to look at"]
fn render_the_settings_example() {
    let Some(dir) = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR") else {
        return;
    };
    let dir = std::path::Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' directory");
    fn shoot<'a>(
        dir: &std::path::Path,
        name: &str,
        build: &mut dyn FnMut() -> Element<'a, Message>,
        room: Size,
    ) {
        crate::evidence_tests::shoot_built(
            dir,
            name,
            build,
            Size::new(room.width as u32, room.height as u32),
            None,
            false,
            &[],
        );
    }
    let page = settings_page();
    let app = App::drawn(&page);
    for stage in 0..5 {
        let room = frame_of_stage(&page, stage).room;
        shoot(
            dir,
            &format!("settings-{}x{}", room.width, room.height),
            &mut || app.settings().into(),
            room,
        );
    }
    let rows = || -> Element<'_, Message> {
        let control = |id| Switch::new(id == 1, Message::Set(id, id != 1));
        let section: Part<'_, Message> = SettingsSection::new("rows", "Setting rows")
            .rows([
                (
                    "theme",
                    SettingRow::new("Follow the system theme", control(0)),
                ),
                (
                    "column",
                    SettingRow::new("Reading column", control(1))
                        .description("How wide the text of a conversation is."),
                ),
                (
                    "keep",
                    SettingRow::new("Keep conversations", control(2)).description(
                        "How long a closed conversation stays in the list before it \
                         is put away, and whether its files are kept with it.",
                    ),
                ),
            ])
            .into();
        stages(
            Vec::<Part<'_, Message>>::new(),
            column(Kind::Page, [section]),
        )
        .into()
    };
    shoot(dir, "setting-rows", &mut { rows }, Size::new(420.0, 300.0));
    // The row with a preview, in the room of each of the four frames
    // that draw it, as the one item of a card: the card adds its tone and
    // no room.
    let frames = preview_frames(&page);
    let drawn = frames[0]
        .part("setting-row/preview")
        .expect("the sample is drawn");
    for frame in frames {
        let row = || -> Element<'_, Message> {
            let sample = Sample {
                words: drawn.text.join(" "),
                width: drawn.bounds.width.into(),
                height: drawn.bounds.height.into(),
            };
            let card = column(
                Kind::SettingsCard,
                [row_with_a_preview(frame, sample.into())],
            );
            stages(Vec::<Part<'_, Message>>::new(), card).into()
        };
        shoot(
            dir,
            &format!(
                "setting-row-preview-{}x{}",
                frame.room.width, frame.room.height
            ),
            &mut { row },
            frame.room,
        );
    }
}
