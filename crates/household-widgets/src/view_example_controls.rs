// SPDX-License-Identifier: GPL-3.0-only

//! A section of settings with one of each control and preview that a setting's
//! row may have, written as an application writes it: what the specification's
//! page does not draw. [`Harbour`] is the application's state, and [`Did`] what
//! its settings send.
//!
//! The list of folders is written here and nowhere else in the kit, as it is no
//! component: its row's control adds one, and under the row is a column of
//! lines, each the path of a folder and a button that takes it out.

use super::*;
use cosmic::iced::Color;
use cosmic::widget::icon;

/// What a person did to a setting.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Did {
    AddFolder,
    /// Takes out the folder of this path. It says which, and not where: a second
    /// press that comes before the next view is the same one again.
    RemoveFolder(String),
    ShowSizes(bool),
    Size(u32),
    SizeOf(&'static str, u32),
    Strength(i32),
    Scheme(Scheme),
    Side(Side),
}

/// The colours a chart is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Scheme {
    Dusk,
    Noon,
}

/// Where the list of charts is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// An application's settings.
pub(crate) struct Harbour {
    pub(crate) folders: Vec<String>,
    /// Whether the settings that belong to the size of the text are shown.
    pub(crate) sizes_shown: bool,
    size: u32,
    /// The sizes that differ from it.
    notes: u32,
    captions: u32,
    /// Of the colours, in hundredths.
    pub(crate) strength: i32,
    scheme: Scheme,
    side: Side,
}

impl Harbour {
    pub(crate) fn new() -> Self {
        Self {
            folders: vec![
                "/charts/harbour".to_owned(),
                "/charts/of/the/long/estuary/with/its/islands/tides/pine".to_owned(),
            ],
            sizes_shown: false,
            size: 14,
            notes: 14,
            captions: 12,
            strength: 80,
            scheme: Scheme::Dusk,
            side: Side::Left,
        }
    }

    pub(crate) fn update(&mut self, did: &Did) {
        match did {
            Did::AddFolder => {
                let path = "/charts/elm".to_owned();
                if !self.folders.contains(&path) {
                    self.folders.push(path);
                }
            }
            Did::RemoveFolder(gone) => self.folders.retain(|path| path != gone),
            Did::ShowSizes(shown) => self.sizes_shown = *shown,
            Did::Size(size) => self.size = *size,
            Did::SizeOf("notes", size) => self.notes = *size,
            Did::SizeOf(_, size) => self.captions = *size,
            Did::Strength(strength) => self.strength = *strength,
            Did::Scheme(scheme) => self.scheme = *scheme,
            Did::Side(side) => self.side = *side,
        }
    }

    /// The settings as a section of a page, called `controls`. `send` makes the
    /// page's message of what was done.
    pub(crate) fn section<'a, M: Clone + 'static>(
        &self,
        send: fn(Did) -> M,
    ) -> SettingsSection<'a, M> {
        let words = DisclosureWords {
            show_details: "Show details".to_owned(),
            hide_details: "Hide details".to_owned(),
        };
        let sizes = |chosen: u32, of: fn(u32) -> Did| {
            let sizes = [12, 14, 16, 18].map(|size| Choice::new(size, size.to_string()));
            Dropdown::new(sizes, &chosen, |size| send(of(size)))
        };
        let shown = self.sizes_shown;
        let size = row(
            Kind::GroupRelated,
            [
                sizes(self.size, Did::Size).named("choice"),
                Disclosure::new(shown, |shown| send(Did::ShowSizes(shown)), &words).into(),
            ],
        );
        let strength = Slider::new(0..=100, 5, self.strength, move |strength| {
            send(Did::Strength(strength))
        });
        let schemes = [
            Choice::new(Scheme::Dusk, "Dusk"),
            Choice::new(Scheme::Noon, "Noon"),
        ];
        let scheme = Dropdown::new(schemes, &self.scheme, |scheme| send(Did::Scheme(scheme)));
        let sides = [
            Choice::new(Side::Left, "Left"),
            Choice::new(Side::Right, "Right"),
        ];
        SettingsSection::new("controls", "Harbour")
            .rows([
                (
                    "folders",
                    SettingRow::new(
                        "Folders",
                        ActionButton::secondary("Add folder", send(Did::AddFolder)),
                    )
                    .description("Where the charts are read from.")
                    .under(self.folders(send)),
                ),
                ("size", SettingRow::new("Size of the text", size)),
            ])
            .inner(
                shown,
                [
                    (
                        "size-notes",
                        SettingRow::new(
                            "Notes",
                            sizes(self.notes, |size| Did::SizeOf("notes", size)),
                        ),
                    ),
                    (
                        "size-captions",
                        SettingRow::new(
                            "Captions",
                            sizes(self.captions, |size| Did::SizeOf("captions", size)),
                        ),
                    ),
                ],
            )
            .rows([
                (
                    "strength",
                    SettingRow::new(
                        "Strength of the colours",
                        strength.says(|strength| format!("{strength}%")),
                    )
                    .preview(self.sample()),
                ),
                (
                    "scheme",
                    SettingRow::new("Colours of the chart", scheme)
                        .description("What the water and the land are drawn in.")
                        .preview(self.colours()),
                ),
                (
                    "side",
                    SettingRow::new(
                        "Side of the list",
                        Segments::new(sides, &self.side, |side| send(Did::Side(side))),
                    ),
                ),
            ])
    }

    /// The folders, one line each. A path that does not fit keeps its end, which
    /// is what tells paths apart.
    fn folders<'a, M: Clone + 'static>(&self, send: fn(Did) -> M) -> Part<'a, M> {
        let line = |path: &String| {
            let bin = icon::from_name("edit-delete-symbolic");
            let gone = send(Did::RemoveFolder(path.clone()));
            let path = Label::new(path.clone()).keeps_its_end();
            row(
                Kind::GroupRelated,
                [
                    path.shrinks_to(Extent::characters(8)).grows(),
                    IconButton::new(bin, "Remove folder", gone).into(),
                ],
            )
        };
        column(Kind::RowList, self.folders.iter().map(line))
    }

    /// The colours of the scheme that is chosen, on its background
    fn colours<'a, M: 'a>(&self) -> Part<'a, M> {
        let (ground, colours) = match self.scheme {
            Scheme::Dusk => (0x1f_2430, [0xff_6b6b, 0x6b_cb77, 0xff_d93d, 0x4d_96ff]),
            Scheme::Noon => (0xfd_f6e3, [0xb0_3a2e, 0x1e_8449, 0x9a_7d0a, 0x21_618c]),
        };
        let colours = colours.map(colour);
        on_ground(colour(ground), Swatches::new(colours)).into()
    }

    /// Words in a colour as strong as is chosen. A colour of the interface's is
    /// no part of it: the ground is the paper of a chart.
    fn sample<'a, M: 'a>(&self) -> Part<'a, M> {
        let ink = Color {
            a: self.strength as f32 / 100.0,
            ..colour(0x21_618c)
        };
        let line = Swatches::new([ink; 6]);
        on_ground(colour(0xfd_f6e3), line).into()
    }
}

fn colour(rgb: u32) -> Color {
    let [_, red, green, blue] = rgb.to_be_bytes();
    Color::from_rgb8(red, green, blue)
}

/// The section by itself
fn alone(harbour: &Harbour) -> View<'static, Did> {
    stages(
        Vec::<Part<'static, Did>>::new(),
        Part::from(harbour.section(|did| did)),
    )
}

const WIDES: [f32; 5] = [900.0, 660.0, 420.0, 260.0, 208.0];

// Every setting of the section is laid out with no mistake, closed and open, in
// rooms from a wide one to 208, the least a card with a long title needs. No
// part is wider than the room.
#[test]
fn one_of_each_has_no_mistake_in_any_room() {
    for shown in [false, true] {
        let harbour = Harbour {
            sizes_shown: shown,
            ..Harbour::new()
        };
        for wide in WIDES {
            let view = alone(&harbour);
            let room = Size::new(wide, 2000.0);
            let problems = view.problems(&renderer(), room);
            assert!(problems.is_empty(), "{wide}: {problems:?}");
            let boxes = view.shown(&renderer(), room).boxes();
            for (path, at) in &boxes {
                assert!(at.x + at.width <= wide + 0.01, "{path} at {wide}: {at:?}");
            }
        }
    }
}

// A folder that is taken out goes, and one that is added comes, and nothing of
// the row over them moves; with no folder there is nothing under it.
#[test]
fn the_folders_come_and_go_under_their_row() {
    let mut harbour = Harbour::new();
    let parts = |harbour: &Harbour| {
        let shown = alone(harbour).shown(&renderer(), Size::new(660.0, 2000.0));
        let boxes = shown.boxes();
        let part = |name: &str| named(&boxes, &format!("controls/card/folders/{name}"));
        let under = (boxes.iter()).find(|(path, _)| path == "controls/card/folders/under");
        (
            part("label"),
            part("control"),
            under.map(|(_, at)| at.height),
        )
    };
    let (label, control, two) = parts(&harbour);
    assert_eq!(two, Some(2.0 * 32.0 + 4.0));
    harbour.update(&Did::AddFolder);
    assert_eq!(parts(&harbour), (label, control, Some(3.0 * 32.0 + 8.0)));
    // Pressed twice before the next view, a button takes out its own alone
    let last = harbour.folders[2].clone();
    for _ in 0..2 {
        harbour.update(&Did::RemoveFolder(last.clone()));
    }
    assert_eq!(parts(&harbour), (label, control, Some(2.0 * 32.0 + 4.0)));
    for path in harbour.folders.clone() {
        harbour.update(&Did::RemoveFolder(path));
    }
    assert_eq!(parts(&harbour), (label, control, None));
}
