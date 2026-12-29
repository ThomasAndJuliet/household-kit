// SPDX-License-Identifier: GPL-3.0-only

//! How long a pass over a list of 1,000 rows takes, each like a setting's, with
//! the list whole and with it windowed. A measurement and no test: it prints
//! times and holds none of them to a limit.
//!
//! A pass is what an application waits for: the view made, and laid out over the
//! widgets kept from the last one.

use super::*;
use crate::settings::{InItsCard, Place, SettingRow};
use crate::view::{Dropdown, Switch};
use std::time::Duration;

const ROWS: usize = 1000;
/// How many times each thing is timed.
const TIMES: usize = 60;

#[expect(
    clippy::disallowed_methods,
    reason = "the rule of measures, not the rule of texts: a measure is made here, for this measurement"
)]
const CARD: Measure = Measure::named("CARD", 720.0);

struct Rows {
    state: ListState,
    windowed: bool,
    /// Whether each row's setting is on.
    on: Vec<bool>,
    titles: Vec<String>,
    descriptions: Vec<String>,
}

impl Rows {
    fn new(windowed: bool) -> Self {
        let words = ["pine", "elm", "harbour", "lamp", "tides", "bell", "rope"];
        let text = |from: usize, count: usize| {
            let word = |at: usize| words[(from * 3 + at * 5) % words.len()];
            (0..count).map(word).collect::<Vec<_>>().join(" ")
        };
        Self {
            state: ListState::new(),
            windowed,
            on: vec![false; ROWS],
            titles: (0..ROWS)
                .map(|at| format!("{} {at}", text(at, 2)))
                .collect(),
            descriptions: (0..ROWS).map(|at| text(at, [28, 0, 5][at % 3])).collect(),
        }
    }

    fn view(&self) -> View<'_, Message> {
        let list = list(&self.state, Message::Trees);
        let list = if self.windowed { list.windowed() } else { list };
        let section = |section: usize| {
            Group::new(Kind::SettingsSection, format!("section-{section}"))
                .heading(Label::new("Harbours"))
                .framed(Kind::SettingsCard, "card")
                .items(
                    section * 20..(section + 1) * 20,
                    |at| format!("setting-{at}"),
                    |at| {
                        let control: Part<'_, Message> = if at % 3 == 0 {
                            let choices = ["High", "Low"].map(str::to_owned);
                            Dropdown::new(choices, Some(0), |_| Message::Typed).into()
                        } else {
                            Switch::new(self.on[at], Message::Typed).into()
                        };
                        SettingRow::new(self.titles[at].as_str(), control)
                            .description(self.descriptions[at].as_str())
                            .in_place(Place::Card, InItsCard::default())
                    },
                )
        };
        let list = list.groups((0..ROWS / 20).map(section));
        let width = ColumnWidth::between(LEAST, CARD);
        let last = list.in_one_column(width).grows().named("trees");
        stages([] as [Part<'_, Message>; 0], last)
    }
}

/// Prints the median and the 95th percentile of `times`, and the medians of
/// making the view and of laying it out.
fn print(list: &str, what: &str, times: &[[Duration; 2]]) {
    let at = |of: &dyn Fn(&[Duration; 2]) -> Duration, hundredth: usize| {
        let mut times: Vec<f64> = times.iter().map(|t| of(t).as_secs_f64() * 1e3).collect();
        times.sort_by(f64::total_cmp);
        times[(times.len() * hundredth / 100).min(times.len() - 1)]
    };
    let whole = |[made, laid]: &[Duration; 2]| *made + *laid;
    println!(
        "| {list} | {what} | {:.2} | {:.2} | {:.2} | {:.2} |",
        at(&whole, 50),
        at(&whole, 95),
        at(&|times| times[0], 50),
        at(&|times| times[1], 50),
    );
}

/// One pass, and how long its two halves took.
fn pass(rows: &Rows, cache: &mut Option<Cache>, renderer: &mut cosmic::Renderer) -> [Duration; 2] {
    let started = Instant::now();
    let view: Element<'_, Message> = rows.view().into();
    let made = started.elapsed();
    let kept = cache.take().unwrap_or_default();
    let ui = Ui::build(view, Size::new(900.0, 900.0), kept, renderer);
    let laid = started.elapsed() - made;
    *cache = Some(ui.into_cache());
    [made, laid]
}

// Run in release mode with `--ignored --nocapture`, with nothing else running.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_a_pass_over_a_thousand_rows() {
    println!("| list | what | median, ms | 95th, ms | making the view | laying it out |");
    println!("|---|---|---|---|---|---|");
    let mut renderer = renderer();
    for (name, windowed) in [("whole", false), ("windowed", true)] {
        let mut first = Vec::new();
        for run in 0..13 {
            crate::layout::drop_kept();
            let took = pass(&Rows::new(windowed), &mut None, &mut renderer);
            // Three to warm up
            if run >= 3 {
                first.push(took);
            }
        }
        print(name, "the first view", &first);
        let mut rows = Rows::new(windowed);
        let mut cache = None;
        for _ in 0..3 {
            pass(&rows, &mut cache, &mut renderer);
        }
        let mut times = Vec::new();
        for _ in 0..TIMES {
            times.push(pass(&rows, &mut cache, &mut renderer));
        }
        print(name, "nothing changed", &times);
        let mut times = Vec::new();
        for at in 0..TIMES {
            let seen = 1 + 3 * (at % 3);
            rows.on[seen] = !rows.on[seen];
            times.push(pass(&rows, &mut cache, &mut renderer));
        }
        print(name, "a switch turned", &times);
        let mut times = Vec::new();
        for at in 0..TIMES {
            let to = format!("setting-{}", at * 16);
            rows.state.reveal(to, Reveal::Start);
            times.push(pass(&rows, &mut cache, &mut renderer));
        }
        print(name, "16 rows further", &times);
    }
}
