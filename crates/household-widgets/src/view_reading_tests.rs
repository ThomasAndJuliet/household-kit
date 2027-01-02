// SPDX-License-Identifier: GPL-3.0-only

//! Every text that the kit draws can be read (`crate::reading`): a leaf that draws words
//! with the toolkit's text alone looks like the others, and nothing else tells that they
//! cannot be selected. So what each part draws is compared with what answers when the
//! texts are asked.

use super::*;
use crate::reading::selecting::boxes_for_tests;
use crate::window::fixture::Mounted;
use cosmic::Element;
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::{Rectangle, Size};
use std::num::NonZeroU32;
use std::time::Instant;

/// The parts that draw words which are not read, each with its reason
const NOT_READ: [(&str, &str); 4] = [
    (
        "a displayed formula",
        "it is read with the document that it stands in",
    ),
    (
        "a search box",
        "a box that is typed in has a selection of its own",
    ),
    ("a wide search box", "as a search box"),
    ("a search box that grows", "as a search box"),
];

type Things = Vec<(&'static str, Part<'static, ()>)>;

/// A wait that is long and says so
#[cfg(feature = "wait")]
fn a_wait() -> Things {
    let mut waits = household_wait::Waits::default();
    let spec = household_wait::Spec::new(household_wait::Kind::Person, "Counting the lamps");
    let wait = household_wait::WaitView {
        id: waits.start(spec, |_| async { Ok(()) }).0,
        label: "Counting the lamps",
        shown: household_wait::Tier::Bar,
        progress: None,
        stalled: true,
        cancellable: false,
    };
    vec![("a wait", WaitLine::of(&wait).into_part())]
}

#[cfg(not(feature = "wait"))]
fn a_wait() -> Things {
    Things::new()
}

/// The parts that the other tests have no list of
fn others() -> Things {
    let steps: &'static [PlanStep<'static>; 2] = Box::leak(Box::new([
        PlanStep::done("Dig the bed"),
        PlanStep::under_way("Sow the beans"),
    ]));
    let steps_open = PlanSteps::new(steps, true, ());
    let steps_shut = PlanSteps::new(steps, false, ());
    let card = RequestCard::<'static, u32, ()>::new(1, "Harbour master", "2 min")
        .subtitle("asks to light")
        .waiting_behind(2);
    let picture = || cosmic::widget::icon::from_name("document-save-symbolic");
    let three = NonZeroU32::MIN.saturating_add(2);
    let mut things = vec![
        (
            "a label",
            Label::new("High water").description("At six").into(),
        ),
        (
            "a text",
            leaf(Text::new(TextStyle::Interface, "High water")),
        ),
        (
            "a slider",
            Slider::new(-20..=20, 4, 8, |_| ())
                .says(|value| format!("{value} %"))
                .into(),
        ),
        (
            "a count beside an icon",
            Icon::new(picture(), "Lamps")
                .mark(Mark::count(three, "3 running"))
                .into_part(),
        ),
        ("the steps of a plan", steps_open.into_part()),
        ("a plan that is shut", steps_shut.into_part()),
        (
            "a request",
            RequestPlace::new("ask", Some(card.sent("Allowed"))).into(),
        ),
        (
            "figures",
            Figures::new("1 min 35")
                .under("48.2k")
                .into_part(false, false),
        ),
        (
            "figures on one line",
            Figures::new("1 min 35")
                .under("48.2k")
                .into_part(true, false),
        ),
        (
            "a ring with its value",
            Gauge::ring(share(), "Water").value_beside().into_part(),
        ),
        (
            "a bar with its value",
            Gauge::bar(share(), "Water").value_beside().into_part(),
        ),
        (
            "a conversation",
            ConversationRow::new("Garden plans", "2 h", ())
                .place("Allotment")
                .message("The beans can go out in May.")
                .into_part(),
        ),
        (
            "nothing yet",
            NothingYet::new(picture(), "No lamps", "Add one to begin.").into_part(),
        ),
        (
            "a heading",
            GroupHeading::new("Finished")
                .tally(Tally::new(8).failed(1))
                .into_part(),
        ),
        (
            "a heading that folds",
            GroupHeading::folds("Finished", false, ()).into_part(),
        ),
        ("a divider", GroupHeading::divider("Finished").into_part()),
    ];
    things.extend(a_wait());
    things
}

/// A text of a document, or a formula that is displayed
#[cfg(feature = "content")]
#[derive(Clone, Value)]
struct Content {
    source: &'static str,
    is_formula: bool,
}

#[cfg(feature = "content")]
impl<'a, M: 'a> Leaf<'a, M> for Content {
    fn view(&self, _: Level) -> Element<'a, M> {
        use crate::content::{InlineContent, formula, inline_text_shared};
        let style = TextStyle::Interface;
        if self.is_formula {
            return formula(self.source, style).into();
        }
        inline_text_shared(InlineContent::parse(self.source).into(), style).into()
    }
}

#[cfg(feature = "content")]
fn content() -> Things {
    let content = |source, is_formula| leaf(Content { source, is_formula });
    vec![
        ("an inline text", content("The **old** lamp", false)),
        ("a displayed formula", content("x + 1", true)),
    ]
}

#[cfg(not(feature = "content"))]
fn content() -> Things {
    Vec::new()
}

fn share() -> household_tones::Share {
    household_tones::Share::of(40.0, 100.0).expect("a share")
}

/// The texts that the widgets tell of: a formula is drawn as a picture, and has words
struct Told(Vec<(Rectangle, String)>);

impl Operation for Told {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.push((bounds, text.to_owned()));
    }
}

/// The words in what `view` shows that nobody answers for
fn unread<M: Clone + 'static>(view: &dyn Fn() -> Element<'static, M>, room: Size) -> Vec<String> {
    let mut window = Mounted::new(room);
    window.frame(view, Instant::now());
    let mut drawn = window.words_drawn(view);
    let mut told = Told(Vec::new());
    window.operate(view, &mut told);
    drawn.append(&mut told.0);
    let boxes = boxes_for_tests(&mut |operation| window.operate(view, operation));
    let is_read = |at: Rectangle| {
        let boxes = boxes.iter().map(|it| it.expand(1.0));
        boxes.into_iter().any(|it| it.contains(at.center()))
    };
    let unread = drawn.into_iter().filter(|(at, _)| !is_read(*at));
    unread.map(|(_, words)| words).collect()
}

#[test]
fn every_text_that_is_drawn_is_read_or_has_its_reason() {
    let stands_on = super::stands_on_tests::PARTS;
    let stands_on = stands_on.into_iter().map(|(name, _, made)| (name, made()));
    let things = super::popup_shape_tests::things().into_iter();
    let mut wrong = Vec::new();
    for (name, part) in things.chain(stands_on).chain(others()).chain(content()) {
        let view = || -> Element<'static, ()> {
            stages(
                [] as [Part<'_, ()>; 0],
                column(Kind::GroupSeparate, [part.clone()]),
            )
            .into()
        };
        let unread = unread(&view, Size::new(420.0, 260.0));
        let has_a_reason = NOT_READ.iter().any(|(not_read, _)| *not_read == name);
        if unread.is_empty() == has_a_reason {
            wrong.push((name, unread));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// The Settings page with one of each control that a row can have. What is not read is in
// its search box.
#[test]
fn every_text_of_a_settings_page_is_read() {
    let app: &'static _ = Box::leak(Box::new(super::example_tests::with_controls()));
    let view = move || app.settings().into();
    for room in [Size::new(1_600.0, 2_400.0), Size::new(360.0, 3_000.0)] {
        assert_eq!(unread(&view, room), ["Search settings"], "{room:?}");
    }
}
