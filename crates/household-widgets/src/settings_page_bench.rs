// SPDX-License-Identifier: GPL-3.0-only

//! How long a Settings page takes that has as many settings as the largest an
//! application has: 17 sections and 120 rows. A measurement and no test: it
//! prints times and holds none of them to a limit.
//!
//! Each time is of what an application waits for: the view made anew and laid
//! out whole over the widgets kept from the last one, and for a frame of
//! scrolling what the events and the drawing cost. Turning what is drawn into
//! pixels is the graphics card's in an application, and is not counted.

use super::*;
use crate::ShortTextBox;
use crate::segmented_control::{self, Choice};
use crate::view::{Dropdown, Leaf, Level, Value};

/// The words the page's texts are made of.
const WORDS: [&str; 24] = [
    "pine", "elm", "willow", "cedar", "tides", "harbour", "lamp", "gate", "rope", "chart",
    "bridge", "stone", "moon", "water", "fog", "bell", "path", "hill", "store", "ledger", "sail",
    "anchor", "orchard", "meadow",
];

/// `count` words, which another `from` begins elsewhere.
fn words(from: usize, count: usize) -> String {
    let word = |at: usize| WORDS[(from * 7 + at * 5) % WORDS.len()];
    (0..count).map(word).collect::<Vec<_>>().join(" ")
}

/// A text box in a row.
#[derive(Clone, Value)]
struct Typed<'a>(&'a ShortTextBox);

impl<'a> Leaf<'a, Message> for Typed<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let entry = crate::view::TextEntry::new(self.0, |_| Message::Close);
        cosmic::widget::container(entry).width(200).into()
    }
}

/// A set of choices, of which the first is chosen.
#[derive(Clone, Value)]
struct Choices(Vec<String>);

impl<'a> Leaf<'a, Message> for Choices {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let choice = |label: &String| Choice {
            label: label.clone(),
            icon: None,
            message: Some(Message::Close),
            tip: None,
        };
        let choices = self.0.iter().map(choice).collect();
        segmented_control::view(choices, Some(0), None, false)
    }
}

struct Setting {
    id: String,
    title: String,
    description: String,
    /// The words of its control's choices.
    choices: Vec<String>,
}

/// The page of the measurement.
struct Large {
    state: State,
    words: PageWords,
    reset: ResetWords,
    typed: ShortTextBox,
    /// Each setting's control, by its number, is on or off.
    on: Vec<bool>,
    /// The headings of the sections, and the settings, of which each section
    /// has its seventeenth.
    headings: Vec<String>,
    settings: Vec<Setting>,
}

const SECTIONS: usize = 17;
const ROWS: usize = 120;

impl Large {
    fn new() -> Self {
        let App {
            words: page, reset, ..
        } = App::new();
        // Of three descriptions one is long enough for two lines, one is
        // short, and one is none.
        let described = [28, 0, 5];
        let setting = |at: usize| Setting {
            id: format!("setting-{at}"),
            title: words(at, 2),
            description: words(at + 3, described[at % 3]),
            choices: (0..2 + at % 2)
                .map(|choice| words(at + choice, 1))
                .collect(),
        };
        Self {
            state: State::new(),
            words: page,
            reset,
            typed: ShortTextBox::starting_with("harbour"),
            on: vec![false; ROWS],
            headings: (0..SECTIONS).map(|at| words(at, 1 + at % 2)).collect(),
            settings: (0..ROWS).map(setting).collect(),
        }
    }

    /// The control of the setting of this number: of 28 that are drawn, 11 are
    /// switches, 6 are dropdowns, 6 are sets of choices and 5 are text boxes.
    fn control(&self, at: usize) -> Part<'_, Message> {
        match at * 11 % 28 {
            0..=10 => Switch::new(self.on[at], |_| Message::Close).into(),
            11..=16 => {
                let labels = self.settings[at].choices.iter().cloned();
                let choices = crate::view::choice::numbered(labels);
                Dropdown::new(choices, &0, |_| Message::Close).into()
            }
            17..=22 => Choices(self.settings[at].choices.clone()).into(),
            _ => Typed(&self.typed).into(),
        }
    }
}

impl Application for Large {
    fn view(&self) -> View<'_, Message> {
        let section = |(section, heading): (usize, &String)| {
            let rows = (section * ROWS / SECTIONS)..((section + 1) * ROWS / SECTIONS);
            let row = |at: usize| {
                let setting = &self.settings[at];
                let row = SettingRow::new(setting.title.clone(), self.control(at))
                    .description(setting.description.clone())
                    .changed(self.on[at], Message::Close, &self.reset);
                (setting.id.clone(), row)
            };
            SettingsSection::new(format!("section-{section}"), heading.clone()).rows(rows.map(row))
        };
        SettingsPage::new(&self.state, Message::Settings, &self.words)
            .header(PageHeader::new("Settings").back(Message::Close, "Back"))
            .second_column_from(format!("section-{}", SECTIONS / 2))
            .sections(self.headings.iter().enumerate().map(section))
            .into()
    }

    fn update(&mut self, message: Message) {
        if let Message::Settings(action) = message {
            drop(self.state.update::<Message>(action));
        }
    }
}

/// How many times each thing is timed.
const TIMES: usize = 100;

/// The rooms of the measurement, each with the stage that is shown in it. The
/// stages before it are tried first, so the last two are those that cost most.
const MEASURED: [(Size, usize); 4] = [
    (Size::new(1600.0, 900.0), 0),
    (Size::new(700.0, 800.0), 2),
    (Size::new(460.0, 340.0), 3),
    (Size::new(460.0, 240.0), 4),
];

// Each room of the measurement has its stage, and has it still when it is as
// much narrower as the measurement makes it.
#[test]
fn the_rooms_of_the_measurement_have_their_stages() {
    let page = Large::new();
    let renderer = renderer();
    for (room, stage) in MEASURED {
        for narrower in [0.0, TIMES as f32] {
            let room = Size::new(room.width - narrower, room.height);
            assert_eq!(
                page.view().shown(&renderer, room).stage(),
                Some(stage),
                "{room:?}"
            );
        }
    }
}

/// Prints the median and the 95th percentile of `times`: of the whole, and the
/// medians of making the view and of the rest.
fn print(room: Size, what: &str, times: &[[Duration; 2]]) {
    let at = |of: &dyn Fn(&[Duration; 2]) -> Duration, hundredth: usize| {
        let mut times: Vec<f64> = times.iter().map(|t| of(t).as_secs_f64() * 1e3).collect();
        times.sort_by(f64::total_cmp);
        times[(times.len() * hundredth / 100).min(times.len() - 1)]
    };
    let whole = |[made, laid]: &[Duration; 2]| *made + *laid;
    println!(
        "| {} x {} | {what} | {:.2} | {:.2} | {:.2} | {:.2} |",
        room.width,
        room.height,
        at(&whole, 50),
        at(&whole, 95),
        at(&|times| times[0], 50),
        at(&|times| times[1], 50),
    );
}

// Run in release mode with `--ignored --nocapture`, with nothing else running.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_a_page_of_a_hundred_and_twenty_settings() {
    println!("| window | what | median, ms | 95th, ms | making the view | the rest |");
    println!("|---|---|---|---|---|---|");
    for (room, stage) in MEASURED {
        // The first view: nothing is known of any text.
        let mut times = Vec::new();
        for run in 0..TIMES + 3 {
            crate::layout::drop_kept();
            let mut window = Window::unshown(Large::new(), room);
            window.with_ui(|_, _, _, _| ());
            // Three to warm up
            if run >= 3 {
                times.push(window.took);
            }
        }
        print(room, "the first view", &times);

        let mut window = Window::new(Large::new(), room);
        assert_eq!(window.stage(), Some(stage));
        let switches: Vec<usize> = (0..ROWS).filter(|at| at * 11 % 28 <= 10).collect();
        let mut times = Vec::new();
        for at in 0..TIMES {
            let pressed = switches[at % switches.len()];
            window.app.on[pressed] = !window.app.on[pressed];
            window.with_ui(|_, _, _, _| ());
            times.push(window.took);
            window.frame();
        }
        print(room, "a press on a switch", &times);

        // Each search is one that was not made before: what one to three
        // letters can be of the page's own words.
        let mut searches: Vec<String> = Vec::new();
        for word in WORDS {
            for end in 1..=3.min(word.len()) {
                if !searches.iter().any(|search| *search == word[..end]) {
                    searches.push(word[..end].to_owned());
                }
            }
            for start in 1..word.len() - 1 {
                let two = &word[start..start + 2];
                if !searches.iter().any(|search| search == two) {
                    searches.push(two.to_owned());
                }
            }
        }
        searches.truncate(TIMES);
        assert_eq!(searches.len(), TIMES);
        let mut times = Vec::new();
        for search in &searches {
            let typed = Action(Done::Search(edited(search)));
            drop(window.app.state.update::<Message>(typed));
            window.with_ui(|_, _, _, _| ());
            times.push(window.took);
            window.frame();
        }
        print(room, "a letter in the search", &times);

        let mut times = Vec::new();
        for at in 0..TIMES {
            let search = format!("zebra{at}");
            let typed = Action(Done::Search(edited(&search)));
            drop(window.app.state.update::<Message>(typed));
            window.with_ui(|_, _, _, _| ());
            times.push(window.took);
            assert!(window.items().is_empty());
            window.frame();
        }
        print(room, "a search that finds nothing", &times);
        drop(
            window
                .app
                .state
                .update::<Message>(Action(Done::Search(edited("")))),
        );
        window.frame();

        let mut times = Vec::new();
        for _ in 0..TIMES {
            window.room.width -= 1.0;
            window.with_ui(|_, _, _, _| ());
            times.push(window.took);
            window.frame();
        }
        assert_eq!(window.stage(), Some(stage));
        print(room, "a pixel narrower", &times);
        window.resize(room);

        // The pointer is over the settings. Where another section is reached
        // the page says so, and the view is made again in the same frame.
        window.wheel(1.0);
        let mut times = Vec::new();
        for _ in 0..TIMES {
            let read = window.app.state.list.groups_in_view().to_vec();
            let theme = Theme::light();
            let mut took = window.with_ui(|ui, renderer, pointer, sent| {
                let started = Instant::now();
                let wheel = mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -20.0 },
                };
                let drawn = window::Event::RedrawRequested(Instant::now());
                let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
                let events = [Event::Mouse(wheel), Event::Window(drawn)];
                let _ = ui.update(&events, pointer, renderer, clipboard, sent);
                let style = renderer::Style {
                    icon_color: cosmic::iced::Color::BLACK,
                    text_color: cosmic::iced::Color::BLACK,
                    scale_factor: 1.0,
                };
                ui.draw(renderer, &theme, &style, pointer);
                [Duration::ZERO, started.elapsed()]
            });
            if window.app.state.list.groups_in_view() != read {
                window.with_ui(|_, _, _, _| ());
                took[0] += window.took[0];
                took[1] += window.took[1];
            }
            times.push(took);
        }
        assert!(window.scrolled() > 1000.0);
        print(room, "a frame of scrolling", &times);
    }
}
