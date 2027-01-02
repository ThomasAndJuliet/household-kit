// SPDX-License-Identifier: GPL-3.0-only

//! How long a list of 1,000 rows and one of 10,000 take, each row like a
//! setting's: all built, and given as rows, in sections of 20 and in one group. A measurement and no test:
//! it prints times and holds none of them to a limit.
//!
//! One group is the shape of the long lists that applications have, and the one to
//! read when asking whether a view is quick enough. The sections of 20 beside it say
//! what groups cost.
//!
//! A pass is what an application waits for: the view made, and laid out over the
//! widgets kept from the last one. An event and a frame are given to a view that
//! is there already.

use super::*;
use crate::settings::{InItsCard, Place, SettingRow};
use crate::view::{Choice, Dropdown, Switch};
use crate::window::fixture::NoMenus;
use crate::window::{UiEvent, WindowUi};
use std::time::Duration;

/// The room of the window.
const WINDOW: Size = Size::new(900.0, 900.0);

#[expect(
    clippy::disallowed_methods,
    reason = "the rule of measures, not the rule of texts: a measure is made here, for this measurement"
)]
const CARD: Measure = Measure::named("CARD", 720.0);

/// The mark of something that is busy, which asks for frame after frame.
#[derive(Clone, Copy, Value)]
struct Turning;

impl<'a> Leaf<'a, Message> for Turning {
    fn view(&self, _: Level) -> Element<'a, Message> {
        crate::busy::spinner(crate::text_style::TextStyle::Interface).into()
    }
}

struct Settings {
    state: ListState,
    is_whole: bool,
    sections: Vec<Vector<Setting>>,
    /// The rows with this number or a lower one are shown.
    to: usize,
}

#[derive(Clone)]
struct Setting {
    at: usize,
    key: Name,
    title: String,
    description: String,
    is_on: bool,
}

impl Settings {
    fn new(rows: usize, section: usize, is_whole: bool) -> Self {
        let words = ["pine", "elm", "harbour", "lamp", "tides", "bell", "rope"];
        let text = |from: usize, count: usize| {
            let word = |at: usize| words[(from * 3 + at * 5) % words.len()];
            (0..count).map(word).collect::<Vec<_>>().join(" ")
        };
        let setting = |at: usize| Setting {
            at,
            key: format!("setting-{at}").into(),
            title: format!("{} {at}", text(at, 2)),
            description: text(at, [28, 0, 5][at % 3]),
            is_on: false,
        };
        let sections = (0..rows).step_by(section);
        Self {
            state: ListState::new(),
            is_whole,
            sections: sections
                .map(|from| (from..(from + section).min(rows)).map(setting).collect())
                .collect(),
            to: usize::MAX,
        }
    }

    fn change(&mut self, at: usize) -> &mut Setting {
        let section = self.sections[0].len();
        &mut self.sections[at / section][at % section]
    }

    fn view(&self) -> View<'_, Message> {
        let list = list(&self.state, Message::Trees);
        let list = if self.is_whole { list.whole() } else { list };
        let list = list.groups(self.sections.iter().enumerate().map(|(at, settings)| {
            let rows = Rows::of(settings, |setting| setting.key.clone());
            Group::new(Kind::SettingsSection, format!("section-{at}"))
                .heading(Label::new("Harbours"))
                .framed(Kind::SettingsCard, "card")
                .rows(
                    rows.shown_by(&self.to, |to, setting| setting.at <= *to),
                    |setting| {
                        let control: Part<'_, Message> = if setting.at % 3 == 0 {
                            let choices = [Choice::new(0, "High"), Choice::new(1, "Low")];
                            Dropdown::new(choices, &0, |_| Message::Typed).into()
                        } else {
                            Switch::new(setting.is_on, |_| Message::Typed).into()
                        };
                        // One that turns, in the first view.
                        let control = if setting.at == 1 {
                            Turning.into_part()
                        } else {
                            control
                        };
                        SettingRow::new(setting.title.as_str(), control)
                            .description(setting.description.as_str())
                            .in_place(Place::Card, InItsCard::default())
                    },
                )
        }));
        let width = ColumnWidth::between(LEAST, CARD);
        let last = list.in_one_column(width).grows().named("trees");
        stages([] as [Part<'_, Message>; 0], last)
    }
}

/// Prints the median and the 95th percentile of `times`, and the medians of
/// making the view and of what came after.
fn print(list: &str, what: &str, times: &[[Duration; 2]]) {
    let at = |of: &dyn Fn(&[Duration; 2]) -> Duration, hundredth: usize| {
        let mut times: Vec<f64> = times.iter().map(|t| of(t).as_secs_f64() * 1e3).collect();
        times.sort_by(f64::total_cmp);
        times[(times.len() * hundredth / 100).min(times.len() - 1)]
    };
    let whole = |[made, after]: &[Duration; 2]| *made + *after;
    println!(
        "| {list} | {what} | {:.2} | {:.2} | {:.2} | {:.2} |",
        at(&whole, 50),
        at(&whole, 95),
        at(&|times| times[0], 50),
        at(&|times| times[1], 50),
    );
}

/// The rows in a window, with the widgets kept from one view to the next.
struct Shown {
    rows: Settings,
    owner: WindowUi<NoMenus>,
    cache: Cache,
    renderer: cosmic::Renderer,
}

impl Shown {
    fn new(rows: usize, section: usize, is_whole: bool) -> Self {
        Self {
            rows: Settings::new(rows, section, is_whole),
            owner: WindowUi::new(crate::window::fixture::icon),
            cache: Cache::default(),
            renderer: renderer(),
        }
    }

    /// The view made and laid out, and then `run` with it. How long the two halves
    /// took, and what `run` says.
    fn with_view<T>(
        &mut self,
        run: impl FnOnce(
            &mut UserInterface<'_, UiEvent<NoMenus, Message>, cosmic::Theme, cosmic::Renderer>,
            &mut cosmic::Renderer,
            &mut Vec<UiEvent<NoMenus, Message>>,
        ) -> T,
    ) -> ([Duration; 2], T) {
        let started = Instant::now();
        let view: Element<'_, Message> = self.rows.view().into();
        let root = self.owner.mount(view, Vec::new(), |message| message);
        let made = started.elapsed();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(root, WINDOW, cache, &mut self.renderer);
        let laid = started.elapsed() - made;
        let mut sent = Vec::new();
        let out = run(&mut ui, &mut self.renderer, &mut sent);
        self.cache = ui.into_cache();
        for event in sent {
            match event {
                UiEvent::Internal(action) => self.owner.apply(action),
                UiEvent::Application(Message::Trees(action)) => {
                    drop(self.rows.state.update::<Message>(action));
                }
                UiEvent::Application(Message::Typed) => {}
            }
        }
        ([made, laid], out)
    }

    fn pass(&mut self) -> [Duration; 2] {
        self.with_view(|_, _, _| ()).0
    }

    /// How long `event` takes in a view that was drawn once, and the drawing of
    /// it too where it is a frame.
    fn event(&mut self, event: &Event) -> [Duration; 2] {
        let pointer = mouse::Cursor::Available(Point::new(450.0, 450.0));
        let took = self.with_view(|ui, renderer, sent| {
            let clipboard = &mut cosmic::iced::advanced::clipboard::Null;
            let frame = Event::Window(window::Event::RedrawRequested(Instant::now()));
            let theme = cosmic::Theme::light();
            let colour = theme.cosmic().on_bg_color().into();
            let style = cosmic::iced::advanced::renderer::Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            };
            for _ in 0..2 {
                let _ = ui.update(
                    std::slice::from_ref(&frame),
                    pointer,
                    renderer,
                    clipboard,
                    sent,
                );
                ui.draw(renderer, &theme, &style, pointer);
            }
            let started = Instant::now();
            let _ = ui.update(
                std::slice::from_ref(event),
                pointer,
                renderer,
                clipboard,
                sent,
            );
            if matches!(event, Event::Window(_)) {
                ui.draw(renderer, &theme, &style, pointer);
            }
            started.elapsed()
        });
        [Duration::ZERO, took.1]
    }
}

/// Selects the whole of a text that is read: three clicks at each of these places, until
/// one is on its letters and there is something to copy
fn select(shown: &mut Shown) {
    // Ctrl+C is for the window in front
    shown.owner.set_focused_for_tests(true);
    let copied = shown.with_view(|ui, renderer, sent| {
        let mut clip = crate::window::fixture::Clip::default();
        let mut copy = crate::window::fixture::typing('c');
        if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = &mut copy {
            *modifiers = keyboard::Modifiers::CTRL;
        }
        let button = mouse::Button::Left;
        let click = [
            Event::Mouse(mouse::Event::ButtonPressed(button)),
            Event::Mouse(mouse::Event::ButtonReleased(button)),
        ];
        for down in 4..80 {
            let pointer = mouse::Cursor::Available(Point::new(130.0, down as f32 * 10.0));
            for event in click.iter().cycle().take(6).chain([&copy]) {
                let event = std::slice::from_ref(event);
                let _ = ui.update(event, pointer, renderer, &mut clip, sent);
            }
            if clip.0.is_some() {
                break;
            }
        }
        clip.0
    });
    assert!(copied.1.is_some(), "a text is selected");
}

// Run in release mode with `--ignored --nocapture`, with nothing else running.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_a_pass_over_long_lists() {
    println!("| list | what | median, ms | 95th, ms | making the view | after that |");
    println!("|---|---|---|---|---|---|");
    // How many times each thing is timed: fewer where one takes a second.
    let lists = [
        ("all built", 1000, 20, 60),
        ("rows", 1000, 20, 60),
        ("rows", 10_000, 20, 60),
        ("rows in one group", 1000, 1000, 60),
        ("rows in one group", 10_000, 10_000, 60),
    ];
    for (kind, rows, section, times) in lists {
        let name = format!("{kind}, {rows}");
        let new = || Shown::new(rows, section, kind == "all built");
        let first = (0..13).map(|_| {
            crate::layout::drop_kept();
            new().pass()
        });
        // Three to warm up.
        let first: Vec<_> = first.skip(3).collect();
        print(&name, "the first view", &first);
        let mut shown = new();
        for _ in 0..3 {
            shown.pass();
        }
        let mut time = |what: &str, one: &mut dyn FnMut(&mut Shown, usize) -> [Duration; 2]| {
            let taken: Vec<_> = (0..times).map(|at| one(&mut shown, at)).collect();
            print(&name, what, &taken);
        };
        time("nothing changed", &mut |shown, _| shown.pass());
        time("a switch turned", &mut |shown, at| {
            let seen = 2 + 3 * (at % 3);
            let setting = shown.rows.change(seen);
            setting.is_on = !setting.is_on;
            shown.pass()
        });
        time("one far away changed", &mut |shown, _| {
            let setting = shown.rows.change(rows / 2);
            setting.is_on = !setting.is_on;
            shown.pass()
        });
        time("one added at the end", &mut |shown, at| {
            let setting = Setting {
                at: 0,
                key: format!("new-{at}").into(),
                ..shown.rows.change(rows - 1).clone()
            };
            let last = shown.rows.sections.last_mut();
            last.expect("there is a section").push_back(setting);
            shown.pass()
        });
        time("the filter changed", &mut |shown, at| {
            shown.rows.to = [rows / 2, usize::MAX][at % 2];
            shown.pass()
        });
        time("a new order", &mut |shown, _| {
            let sections = shown.rows.sections.iter_mut();
            sections.for_each(|section| *section = section.iter().rev().cloned().collect());
            shown.pass()
        });
        let frame = Event::Window(window::Event::RedrawRequested(Instant::now()));
        time("a frame with a busy mark", &mut |shown, _| {
            shown.event(&frame)
        });
        time("the same, with a text selected", &mut |shown, at| {
            if at == 0 {
                select(shown);
            }
            shown.event(&frame)
        });
        let turned = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -120.0 },
        });
        time("the wheel turned", &mut |shown, _| shown.event(&turned));
        time("16 rows further", &mut |shown, at| {
            let to = format!("setting-{}", at * 16);
            shown.rows.state.reveal(to, Reveal::Start);
            shown.pass()
        });
    }
}
