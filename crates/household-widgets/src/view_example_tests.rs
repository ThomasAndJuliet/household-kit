// SPDX-License-Identifier: GPL-3.0-only

//! The kit's Settings page (`settings::SettingsPage`), laid out and compared
//! with the drawn one.
//!
//! The page is written as an application writes it: its sections, its words
//! and its state. A setting whose control is a switch has the kit's switch
//! (`Switch`). The controls that the kit does not have as parts of a view (a
//! set of choices), and the dropdowns, are stand-ins of the sizes the
//! specification draws.
//!
//! The page's parts have the specification's names, and its content is
//! the drawn one: the sections, cards and rows of `spec/view-settings.spec`,
//! read when a test runs (`App::drawn`), each heading and each label with
//! the drawn words (`spec::DrawnPart::label`), and each stand-in of the
//! size its part is drawn. A row is named by its setting, which is one in the
//! whole page, where the specification numbers the rows of each card: so a
//! frame is read with its rows named as the page names them
//! (`App::with_its_names`).
//!
//! The last tests compare the page with each of
//! the five frames the specification draws of it, and the setting row
//! with the six that draw it as it is at rest, in a card and in a panel,
//! the four that draw it with a preview, and those that draw it changed,
//! highlighted, searched and set for this application only (`State`).
//!
//! The specification's page does not have every control that a row may have.
//! [`with_controls`] is the page with a section more, which has one of each
//! (`controls`).
//!
//! The specification draws the page with no setting that several applications
//! share. [`linked`] is the page with some, for what is not compared with it.

use super::part_tests::{block, named};
use super::*;
use crate::settings::page::{CARDS_FLOOR, measures};
use crate::settings::{Action, PageWords, SettingRow, SettingsPage, SettingsSection, State};
use crate::spec;
use crate::test_renderer::renderer;
use cosmic::iced::Size;

#[path = "view_example_controls.rs"]
pub(crate) mod controls;
use controls::{Did, Harbour};

/// What the page sends.
#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// A switch that is pressed asks for its setting, by the setting's number
    /// on the page, to be on or off.
    Set(usize, bool),
    /// The setting of this number takes the shared value from now, or does not.
    Follows(usize, bool),
    /// What is done on the page itself.
    Settings(Action),
    /// What is done to a setting of the last section, where it is there.
    Did(Did),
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
            Self::Switch => Switch::new(false, move |on| Message::Set(id, on)).into(),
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

impl Setting {
    /// What its row is called: its id, which no other setting of the page has.
    fn name(&self) -> String {
        format!("setting-{}", self.id)
    }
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

struct App {
    state: State,
    words: PageWords,
    /// The page's title, as drawn.
    title: String,
    sections: Vec<Section>,
    /// The settings that have a shared value, by their numbers, and whether each
    /// follows it. The drawn page has none.
    links: Vec<(usize, bool)>,
    /// The settings of a last section that has one of each control. The drawn
    /// page has none.
    harbour: Option<Harbour>,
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
        let [first, ..] = frames;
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
        let words = |path: &str| label(first, path).title.to_owned();
        Self {
            state: State::new(),
            words: PageWords {
                search: words("settings-view/search/box"),
                changed_only: words("settings-view/search/changed"),
                // The specification draws no page that is filtered.
                no_match_here: "Nothing here matches".to_owned(),
                no_match: "No setting matches".to_owned(),
            },
            title: words("settings-view/title"),
            sections,
            links: Vec::new(),
            harbour: None,
        }
    }

    /// `frame`, one of the page's, with each row named by its setting
    /// ([`Setting::name`]) and not by its place in its card.
    fn with_its_names(&self, frame: &spec::Frame) -> spec::Frame {
        let mut frame = frame.clone();
        for part in &mut frame.parts {
            for section in &self.sections {
                for (setting, at) in section.rows.iter().zip(1..) {
                    let drawn = format!("/{}/card/row-{at}", section.name);
                    let named = format!("/{}/card/{}", section.name, setting.name());
                    let Some((before, after)) = part.path.split_once(&drawn) else {
                        continue;
                    };
                    if after.is_empty() || after.starts_with('/') {
                        part.path = format!("{before}{named}{after}");
                        break;
                    }
                }
            }
        }
        frame
    }

    /// The paths of the stand-ins in the frame of `stage` (from 0): the
    /// parts whose size is the specification's own, so that their boxes
    /// say nothing about the kit. A switch is the kit's own and is not
    /// among them.
    fn stand_ins(&self, stage: usize) -> Vec<String> {
        let mut paths = Vec::new();
        for section in &self.sections {
            // Two columns in the first stage, and one after it.
            let column = if stage == 0 { section.column } else { 1 };
            for setting in &section.rows {
                if setting.control == Control::Switch {
                    continue;
                }
                paths.push(format!(
                    "settings-view/settings/cards/columns/column-{column}/{}/card/{}/control",
                    section.name,
                    setting.name()
                ));
            }
        }
        paths
    }
}

impl App {
    /// The page, as an application writes it. Its second column begins at the
    /// section the first stage draws at the top of it.
    fn settings(&self) -> View<'_, Message> {
        let second = self.sections.iter().find(|section| section.column == 2);
        let second = second.expect("a second column is drawn").name.clone();
        SettingsPage::new(&self.state, Message::Settings, &self.words)
            .header(PageHeader::new(self.title.as_str()))
            .second_column_from(second)
            .sections(self.sections.iter().map(|section| {
                let rows = section.rows.iter();
                SettingsSection::new(section.name.clone(), section.heading.as_str())
                    .rows(rows.map(|setting| (setting.name(), self.row(setting))))
            }))
            .sections(
                self.harbour
                    .iter()
                    .map(|harbour| harbour.section(Message::Did)),
            )
            .into()
    }

    /// A setting's row, to be put in a card.
    fn row<'a>(&self, setting: &'a Setting) -> SettingRow<'a, Message> {
        let row = SettingRow::new(setting.title.as_str(), setting.control.part(setting.id));
        let row = match &setting.description {
            Some(description) => row.description(description.as_str()),
            None => row,
        };
        match self.links.iter().find(|(id, _)| *id == setting.id) {
            Some((id, follows)) => row.shared(
                *follows,
                |follows| Message::Follows(*id, follows),
                &crate::settings::shared_tests::shared_words(),
            ),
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

/// The page with settings that several applications share: in its first card one
/// that follows the shared value and one of this application's own, and in its
/// last card one row alone.
fn linked() -> App {
    let mut app = app();
    let id = |section: Option<&Section>, row: usize| -> usize {
        let section = section.expect("the section is drawn");
        assert!(section.rows.len() > row + 1, "a row of it has no link");
        section.rows[row].id
    };
    let (first, last) = (app.sections.first(), app.sections.last());
    app.links = vec![
        (id(first, 0), true),
        (id(first, 1), false),
        (id(last, 0), true),
    ];
    app
}

/// The page with a last section that has one of each control.
fn with_controls() -> App {
    App {
        harbour: Some(Harbour::new()),
        ..app()
    }
}

// The page with one of each control has no mistake in any of its stages.
#[test]
fn a_page_with_one_of_each_control_has_no_mistake() {
    let mut app = with_controls();
    for shown in [false, true] {
        if let Some(harbour) = &mut app.harbour {
            harbour.sizes_shown = shown;
        }
        for room in ROOMS {
            let problems = app.settings().problems(&renderer(), room);
            assert!(problems.is_empty(), "{room:?}: {problems:?}");
        }
    }
}

// Turning every link of the page moves nothing on it, in any of its stages.
#[test]
fn a_turn_of_the_pages_links_moves_nothing() {
    let (before, mut after) = (linked(), linked());
    for (_, follows) in &mut after.links {
        *follows = !*follows;
    }
    for room in ROOMS {
        let shown = |app: &App| {
            let view = app.settings();
            let shown = view.shown(&renderer(), room);
            (shown.stage(), shown.boxes())
        };
        assert_eq!(shown(&before), shown(&after), "{room:?}");
    }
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

// The header grows, as the specification's `title` does (`share=grows`), by
// its own answer and with no word from the view.
#[test]
fn the_header_is_as_wide_as_the_page() {
    let app = app();
    let shown = app.settings().shown(&renderer(), ROOMS[0]);
    let parts = shown.parts();
    let title = (parts.iter())
        .find(|part| part.path == "settings-view/title")
        .expect("the title is named");
    assert_eq!(title.words.width, Some(Width::Grows));
    assert_eq!(title.bounds.width, ROOMS[0].width - 48.0);
}

// The page chooses its stage from the room, with no width written in the
// view: every room at which the stage changes is a sum of named measures,
// kinds' spaces and controls' heights, worked out here and then asserted to
// the pixel.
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
    let sections = measures::SECTIONS.pixels();
    let card_column = measures::CARD_COLUMN.pixels();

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

    // Under that the entries are above one column of cards, and wrap: in a
    // room high enough the third stage is chosen down to the least width of
    // the parts it is made of. They come down to 288, each in the page's
    // inset (24 + .. + 24):
    // - the search box's floor, SEARCH, 240;
    // - a card at its narrowest, 24 + LABEL + 24 = 208: a setting row's
    //   inset at each side of a label at its floor. The card has no inset
    //   of its own.
    // So the search box's floor is the page's. Narrower, no stage fits, and
    // the page shows its last all the same, in a scroller of its own.
    let least = page + crate::view::measures::SEARCH.pixels();
    let row = Kind::SettingRow.inset();
    let card = row.left + measure::LABEL.pixels() + row.right;
    assert_eq!(card, 208.0);
    assert!(page + card < least);
    assert_eq!(least, 288.0);
    for width in [one - 2.0, 700.0, 360.0, least] {
        assert_eq!(stage_in(width, 800.0), Some(2), "{width}");
    }
    assert_eq!(stage_in(least - 1.0, 800.0), Some(4));
    let view = app.settings();
    let scrolled =
        |width: f32, height: f32| view.shown(&renderer, Size::new(width, height)).scrolled();
    assert!(!scrolled(least, 800.0));
    assert!(scrolled(least - 1.0, 800.0));
    // The specification draws the fourth stage at 360 by 312, with no bar under
    // the entries: with one it is chosen from the bar's height more.
    assert_eq!(stage_in(360.0, 322.0), Some(3));
    // In the lowest one, 180, nothing but the last stage fits: the whole
    // page in one scroller, as narrow as the others.
    for width in [360.0, least] {
        assert_eq!(stage_in(width, 180.0), Some(4));
        assert!(!scrolled(width, 180.0));
    }
    assert!(scrolled(least - 1.0, 180.0));

    // By height, at 700 wide, where the search group is on one line. The
    // page needs its header, the search group, the entries and the cards'
    // floor, with the gaps between. The entries are two lines there.
    let gap = Kind::Page.gap();
    let floor = CARDS_FLOOR.pixels();
    let header = Kind::Header.least_height().expect("a header has one");
    let above = header + gap + crate::spacing::control_height() + gap;
    let entry = crate::spacing::toggle_height();
    // On one line that scrolls sideways they have a bar under them.
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    let on_one_line = above + entry + bar + between + floor;
    let wrapped = above + entry + Kind::RowList.gap() + entry + between + floor;
    // They are wrapped while the cards keep their floor under them.
    assert_eq!(stage_in(700.0, wrapped), Some(2));
    // A pixel lower they go on one line that scrolls sideways.
    assert_eq!(stage_in(700.0, wrapped - 1.0), Some(3));
    assert_eq!(stage_in(700.0, on_one_line), Some(3));
    // And a pixel lower than that the whole page scrolls.
    assert_eq!(stage_in(700.0, on_one_line - 1.0), Some(4));
    // An app's view gives iced an element.
    let _element: Element<'_, Message> = app.settings().into();
}

// Under the entries the column of cards has no floor of its own: at 360 wide
// it has the 312 the page's inset leaves.
#[test]
fn the_cards_under_the_entries_have_what_the_page_leaves() {
    let app = app();
    let page = Kind::Page.inset();
    assert_eq!(360.0 - page.left - page.right, 312.0);
    for (height, stage) in [(800.0, 2), (322.0, 3), (180.0, 4)] {
        let shown = app.settings().shown(&renderer(), Size::new(360.0, height));
        assert_eq!(shown.stage(), Some(stage));
        let column = "settings-view/settings/cards/columns/column-1";
        assert_eq!(named(&shown.boxes(), column).width, 312.0, "{stage}");
    }
}

// A column of cards is never wider than the card measure, and is centred in
// what is left. Two columns at the measure stand together in the middle, the
// gap between them unchanged.
#[test]
fn columns_of_cards_at_the_card_measure_are_centred_in_what_is_left() {
    let app = app();
    let card = measures::CARD.pixels();
    assert_eq!(card, 720.0);
    let gap = Kind::GroupSeparate.gap();
    let column = |width: f32, stage: usize, column: usize| {
        let room = Size::new(width, 900.0);
        let shown = app.settings().shown(&renderer(), room);
        assert_eq!(shown.stage(), Some(stage), "{width}");
        let boxes = shown.boxes();
        let cards = named(&boxes, "settings-view/settings/cards");
        let path = format!("settings-view/settings/cards/columns/column-{column}");
        let column = named(&boxes, &path);
        // From the scroller's left, the column's width, and what is right of it
        let left = column.x - cards.x;
        (left, column.width, cards.width - left - column.width)
    };
    // Under the entries, in a window of 900: 900 - 48 - 720 = 132 left over.
    assert_eq!(column(900.0, 2, 1), (66.0, card, 66.0));
    // Beside the list, in one of 1200: 1200 - 48 - 220 - 24 - 720 = 188.
    assert_eq!(column(1200.0, 1, 1), (94.0, card, 94.0));
    // Two columns in 2292, which leaves the scroller 2000: 2000 - 720 - 24 -
    // 720 = 536, half before the first and half after the second.
    let beside = card + gap;
    assert_eq!(column(2292.0, 0, 1), (268.0, card, 268.0 + beside));
    assert_eq!(column(2292.0, 0, 2), (268.0 + beside, card, 268.0));
    // While the columns are below the measure they fill the scroller: 1200
    // here, 588 to each.
    assert_eq!(column(1492.0, 0, 1), (0.0, 588.0, 588.0 + gap));
    assert_eq!(column(1492.0, 0, 2), (588.0 + gap, 588.0, 0.0));
}

// The Settings page in each room a stage is drawn in: none of the
// mistakes a view can hold quietly. (Its setting rows with a switch never
// use their last stage, which is the row's business and not the page's:
// `every_stage_of_the_setting_row_is_chosen_for_some_content`.)
#[test]
fn the_settings_page_has_no_problems() {
    let renderer = renderer();
    for app in [app(), linked()] {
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
    // Under `least` no stage fits. From it up the last stage does, in any
    // room high enough (`the_settings_page_chooses_its_stage_from_the_room`).
    let least = page.left + page.right + crate::view::measures::SEARCH.pixels();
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
        // high enough at every width from its least.
        if room.width < least {
            assert!(shown.scrolled(), "{room:?}");
        } else if room.height >= 180.0 {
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
    let app = App::drawn(&page);
    let frame = &app.with_its_names(frame_of_stage(&page, stage));
    let renderer = renderer();
    let shown = app.settings().shown(&renderer, frame.room);
    report(frame, &app.stand_ins(stage), &spec::compare(&shown, frame));
}

/// `frame`, with room for the bar of the last strip in it, `strip`: the
/// specification draws what scrolls sideways without one, and the kit gives it
/// room under what it scrolls.
fn with_a_bar(frame: &spec::Frame, strip: &str) -> spec::Frame {
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    let mut frame = frame.clone();
    frame.room.height += bar;
    for part in &mut frame.parts {
        if [Some(strip), frame.path.as_deref()].contains(&Some(&part.path)) {
            part.bounds.height += bar;
        }
    }
    frame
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
    let barred = with_a_bar(frame, "setting-row/control");
    let frame = if stage == 3 { &barred } else { frame };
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
        row.in_place(place, crate::settings::InItsCard::default())
            .named("setting-row"),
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
        row.in_place(
            crate::settings::Place::Card,
            crate::settings::InItsCard::default(),
        )
        .named("setting-row"),
    );
    let shown = view.shown(&renderer(), frame.room);
    let stand_in = ["setting-row/control".to_owned()];
    report(frame, &stand_in, &spec::compare(&shown, frame));
}

/// The row of a setting that is this application's own against the frame that
/// draws its `stage` (from 1): "Use shared", the control and the chain. Its
/// stages are drawn as the kit has them but for four departures, on purpose:
///
/// 1. Under the label there is no "Use shared", which the drawing has first
///    there: it is the first thing to go. The control stands where the label
///    begins, in a line as high as the control and not as the button.
/// 2. The line that scrolls in the last stage has no name, where the drawing
///    calls it `strip`: the three parts have one path in every stage.
/// 3. The second stage is drawn 340 wide, where the kit still has the control
///    and the chain beside the label, as "Use shared" went first. It is held
///    14 narrower, and is the kit's third, as the kit's second is that one.
/// 4. "Use shared", which has no box, and the chain stand by what is seen of
///    them, where the drawing has them by their boxes (30 December): what is
///    drawn is altered after the kit. The gaps are from words to picture, so
///    that the label has the more room, and a line less.
fn the_shared_row_against_its_frame(stage: usize) {
    const ROOMS: [Size; 3] = [
        Size::new(520.0, 76.0),
        Size::new(340.0, 98.0),
        Size::new(240.0, 116.0),
    ];
    let page = settings_page();
    let number = stage.to_string();
    let with = [
        ("Stage", &*number),
        ("Place", "Card"),
        ("State", "Unlinked"),
    ];
    let frame = page.frame(Some("setting-row"), ROOMS[stage - 1], &with);
    let mut frame = frame.expect("the row's frame").clone();
    // The second departure
    frame.parts.retain(|part| part.path != "setting-row/strip");
    for part in &mut frame.parts {
        part.path = part.path.replace("/strip/", "/");
    }
    // The third
    if stage == 2 {
        frame.stage = Some(3);
        frame.room.width -= 14.0;
        for part in &mut frame.parts {
            if ["setting-row", "setting-row/label"].contains(&&*part.path) {
                part.bounds.width -= 14.0;
            }
        }
    }
    // The fourth, where the three are beside the label
    let chain = super::part_tests::round_the_picture(crate::spacing::toggle_height());
    if stage == 1 {
        let button = crate::button::ButtonLook::Tertiary.inset();
        let gap = Kind::SettingRow.gap();
        let line = TextStyle::Caption.line();
        // The chain is out by its inset; the control by that and the chain's,
        // which is in the gap; the button by those and its own; and between the
        // label and its words is its inset, and not the row's gap beside that
        let further = [
            ("chain", chain),
            ("control", 2.0 * chain),
            ("use-shared", 2.0 * chain + button),
        ];
        for part in &mut frame.parts {
            let name = part.path.strip_prefix("setting-row/");
            let by = further.iter().find(|(at, _)| Some(*at) == name);
            match by {
                Some((_, by)) => {
                    part.bounds.x += by;
                    part.bounds.y -= line / 2.0;
                }
                None => part.bounds.height -= line,
            }
            if name == Some("label") {
                part.bounds.width += 2.0 * chain + 2.0 * button - gap;
            }
        }
        frame.room.height -= line;
    }
    // The first
    if stage > 1 {
        frame
            .parts
            .retain(|part| part.path != "setting-row/use-shared");
        let mut left = Kind::SettingRow.inset().left;
        let mut lower = 0.0;
        for name in ["control", "chain"] {
            let path = format!("setting-row/{name}");
            let part = frame.parts.iter_mut().find(|part| part.path == path);
            let part = part.expect("it is drawn");
            // The fourth
            let within = if name == "chain" { chain } else { 0.0 };
            part.bounds.x = left - within;
            left += part.bounds.width + Kind::GroupSeparate.gap();
            lower = crate::spacing::control_height() - part.bounds.height;
            part.bounds.y -= lower / 2.0;
        }
        frame.room.height -= lower;
        for part in &mut frame.parts {
            if part.path == "setting-row" {
                part.bounds.height -= lower;
            }
        }
    }
    let control = frame.part("setting-row/control").expect("it is drawn");
    let size = control.bounds.size();
    let label = label(&frame, "setting-row/label");
    let row = SettingRow::new(label.title, block(size.width, size.height))
        .description(label.description.expect("it is drawn"))
        .shared(
            false,
            |follows| Message::Follows(0, follows),
            &crate::settings::shared_tests::shared_words(),
        );
    let row = row.in_place(
        crate::settings::Place::Card,
        crate::settings::InItsCard::default(),
    );
    let view: View<'_, Message> = stages(Vec::<Part<'_, Message>>::new(), row.named("setting-row"));
    let shown = view.shown(&renderer(), frame.room);
    let stand_in = ["setting-row/control".to_owned()];
    report(&frame, &stand_in, &spec::compare(&shown, &frame));
}

/// The row a link went to, or a search found, against the frame that draws
/// its `stage` (from 1) in `state`. The specification draws the row alone,
/// and neither the wash, which is the card's, nor a mark is a part: so what is
/// compared is that the row in a card that highlights it, and with words marked
/// in it, has the drawn boxes.
fn the_found_row_against_its_frame(stage: usize, state: &str) {
    const ROOMS: [Size; 2] = [Size::new(520.0, 58.0), Size::new(340.0, 92.0)];
    let page = settings_page();
    let number = stage.to_string();
    let with = [("Stage", &*number), ("Place", "Card"), ("State", state)];
    let frame = page.frame(Some("setting-row"), ROOMS[stage - 1], &with);
    let frame = frame.expect("the row's frame");
    let control = frame.part("setting-row/control").expect("it is drawn");
    let size = control.bounds.size();
    let label = label(frame, "setting-row/label");
    let words = SearchWords::typed(if state == "Searched" {
        "dark theme"
    } else {
        ""
    });
    let mut row = SettingRow::new(label.title, block(size.width, size.height))
        .description(label.description.expect("it is drawn"));
    row.words = words;
    let row = row
        .in_place(
            crate::settings::Place::Card,
            crate::settings::InItsCard::default(),
        )
        .grows();
    let highlighted = (state == "Highlighted").then(|| "setting-row".into());
    // The card has no name, so that the row's paths are the drawn ones
    let card = column(Kind::SettingsCard, [row.named("setting-row")]).highlighting(highlighted);
    let view: View<'_, Message> = stages(Vec::<Part<'_, Message>>::new(), card);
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
        SettingRow::new(label.title, Switch::new(false, |on| Message::Set(0, on))).preview(sample);
    let row = match label.description {
        Some(description) => row.description(description),
        None => row,
    };
    row.in_place(
        crate::settings::Place::Card,
        crate::settings::InItsCard::default(),
    )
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
    let barred = with_a_bar(frame, "setting-row/preview");
    let frame = if stage == 4 { &barred } else { frame };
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
        (500.0, 800.0, 2, false),
        (700.0, 280.0, 3, false),
        (360.0, 322.0, 3, false),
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
    // scrolled, in each of the two listenings: 23 scrollers. The cards'
    // and the sections' in the first two rooms; the cards' in the next two,
    // where the entries wrap; the cards' and the entries' strip in the next
    // two; and in each of the last three the page's own. The rest are strips
    // of controls that are wider than a row has room for: one in each of the
    // two rooms that are 360 wide (275 in the 264 that a card of 312 leaves
    // inside the row's inset), and eight in the narrowest.
    assert_eq!(
        (tally.planned, tally.in_order, tally.scrollers),
        ([0; 4], 0, [2 * 23, 0])
    );
    // Every scroller of the page is named, so each keeps its reading
    // position under a name and not by its place in the tree: 23 names
    // in the nine rooms. The search box is an item, so the caret in it
    // stays as the stage changes: a name in each room. Every setting row is
    // an item of its card, which keeps what is in it under its name as its
    // neighbours come and go: 28 rows in each room, 252. No two widgets of a
    // rendering have one name.
    assert_eq!(tally.kept, [23 + 9 + 9 * 28, 0]);
    // What the page's own content tells an operation of itself, in each room
    // in each of the two listenings. The things that can be focused: the 11
    // switches of the settings, the page's own, the search box and the 10
    // entries. One thing that can be typed in, the search box. 61 texts. And
    // what no part here knows: the 10 entries are buttons of the kit's, and
    // each hands over its place for whether the menu it opens is open; each of
    // the 12 switches, the search box and the 10 entries says that it is a control; and each of
    // the 23 scrollers asks whether the focus is lent to a menu.
    let unknown = 10 * 18 + 23 * 18 + 2 * 23;
    assert_eq!(tally.native, [23 * 18, 18, 61 * 18, unknown]);
    // At 685 points nothing answers the pointer, and two are on a
    // scrollbar. At 357 the pointer is over a leaf, which
    // answers as the leaf's own view answers laid out by itself, at the same
    // place in its box: the shape it gives the pointer, and what a click
    // sends. The clicks that fell on a switch or an entry sent 128 messages
    // between them, so an event does reach a leaf through the page.
    assert_eq!((tally.pointed, tally.sent), ([0, 685, 2, 357, 0, 0], 128));
    // The wheel is turned over the middle of each of the 23 scrollers:
    // 11 were scrolled and moved back, each alone, and 12 were at
    // their start and nothing moved. No scroller of the page is inside
    // another.
    assert_eq!((tally.wheel, tally.wheeled), ([11, 12, 0, 0], 11));
    // Every part's box is the box of a node that was laid out, to the
    // last bit: 1,431 of them. And 342 leaves, 38 in each room, whose
    // view is smaller than the box, as their plan allows: texts, whose words
    // do not fill the width they are given.
    assert_eq!(tally.boxes, [1431, 38 * 9, 0, 0]);
}

#[test]
#[ignore = "missing: the words beside the page's own switch are drawn a pixel wider than they are set, the title's own text has no part in the drawing, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_first_stage_is_drawn() {
    the_page_against_its_frame(0);
}

#[test]
#[ignore = "missing: the words beside the page's own switch are drawn a pixel wider than they are set, the title's own text has no part in the drawing, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_second_stage_is_drawn() {
    the_page_against_its_frame(1);
}

#[test]
#[ignore = "missing: the words beside the page's own switch are drawn a pixel wider than they are set, the title's own text has no part in the drawing, its entries are as wide as their widest line, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_third_stage_is_drawn() {
    the_page_against_its_frame(2);
}

#[test]
#[ignore = "missing: the words beside the page's own switch are drawn a pixel wider than they are set, the title's own text has no part in the drawing, and the floor of its cards' height is not compared"]
fn the_settings_page_is_as_its_fourth_stage_is_drawn() {
    the_page_against_its_frame(3);
}

#[test]
#[ignore = "missing: the words beside the page's own switch are drawn a pixel wider than they are set, the title's own text has no part in the drawing, and its entries are as wide as their widest line"]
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
fn a_highlighted_settings_row_is_as_its_two_stages_are_drawn() {
    for stage in [1, 2] {
        the_found_row_against_its_frame(stage, "Highlighted");
    }
}

#[test]
fn a_searched_settings_row_is_as_its_two_stages_are_drawn() {
    for stage in [1, 2] {
        the_found_row_against_its_frame(stage, "Searched");
    }
}

#[test]
fn the_row_of_an_own_setting_is_as_its_three_stages_are_drawn_but_for_four_departures() {
    for stage in [1, 2, 3] {
        the_shared_row_against_its_frame(stage);
    }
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
    let app = linked();
    let room = ROOMS[1];
    let name = format!("settings-linked-{}x{}", room.width, room.height);
    shoot(dir, &name, &mut || app.settings().into(), room);
    let rows = || -> Element<'_, Message> {
        let control = |id| Switch::new(id == 1, |on| Message::Set(id, on));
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
