// SPDX-License-Identifier: GPL-3.0-only

//! Tests for [`RequestCard`] and [`RequestPlace`]: pointer safety across
//! replacement and gaps, frame focus handoff, scroll reset, typed answers,
//! L7 bounded heights at 260×260 and sizes 14/18, stable height across the
//! four states, assistive technology and light/dark evidence renders.

use super::super::part_tests::boxes_in;
use super::super::{
    ActionButton, ColumnWidth, CommandBox, Field, Group, Icon, InterfaceSize, IntoPart, Kind,
    Label, ListAction, ListRow, ListState, Part, TextEntry, check, column, list, measures,
    scroller, stages,
};
use super::*;
use crate::ShortTextBox;
use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::short_text_box::Action as TextAction;
use crate::test_renderer::renderer;
use crate::text_style::tests::WithInterfaceSize;
use crate::window::fixture::Mounted;
use cosmic::iced::advanced::widget::{Id, operation};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Event, Point, Size, Vector, mouse, touch};
use cosmic::widget::icon;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Embedded symbolic quill SVG so tests and evidence renders do not depend on
/// host icon themes.
const QUILL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="currentColor" d="M13.5 1.5C9.5 2 6 5.5 4.5 9.5L2 14l1.2.5 1.7-2.7c1.6.2 3.4-.3 4.8-1.6l-2.2-.4 3.2-1.1c.9-1.1 1.6-2.4 2.1-3.9L10.7 5l2.5-1.1c.2-.8.3-1.6.3-2.4z"/></svg>"#;

fn quill() -> Icon {
    Icon::silent(icon::from_svg_bytes(QUILL_SVG).symbolic(true))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reply {
    Allow,
    Deny,
    Always,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Answered(u32, Reply),
    AskAgain(u32),
    Copied,
    Draft(TextAction),
    Outside,
    After,
    OpenRow(&'static str),
    List(ListAction),
}

#[derive(Debug, Default)]
struct ScrollOffsets(Vec<f32>);
leaves_the_focus!(ScrollOffsets);
impl LeavesTheFocus for ScrollOffsets {
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        moved: Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.0.push(moved.y);
    }
}

fn part_box(boxes: &[(String, Rectangle)], suffix: &str) -> Rectangle {
    let tail = format!("/{suffix}");
    let found: Vec<_> = boxes
        .iter()
        .filter(|(path, _)| path == suffix || path.ends_with(&tail))
        .collect();
    assert_eq!(found.len(), 1, "{suffix} in {boxes:?}");
    found[0].1
}

fn open_card<'a>(
    id: u32,
    cmd: impl Into<Cow<'a, str>>,
    since: &'a str,
) -> OpenRequest<'a, u32, Msg> {
    RequestCard::new(id, "Check the harbour charts", since)
        .subtitle("asks to run")
        .icon(quill())
        .body(CommandBox::new(cmd))
        .open(
            [
                ActionButton::primary("Allow", Reply::Allow),
                ActionButton::secondary("Deny", Reply::Deny),
                ActionButton::secondary("Always allow", Reply::Always),
            ],
            Msg::Answered,
        )
}

#[test]
fn card_leaves_may_be_kept_by_value() {
    let renderer = renderer();
    assert_eq!(check::<(), _>(&EmptyLeaf, &renderer), []);
    assert_eq!(check::<(), _>(&HeaderIcon { icon: quill() }, &renderer), []);
    assert_eq!(
        check::<(), _>(
            &HeaderText {
                title: Cow::Borrowed("Check the harbour charts"),
                subtitle: Some(Cow::Borrowed("asks to run")),
            },
            &renderer
        ),
        []
    );
    assert_eq!(
        check::<(), _>(
            &SinceText {
                since: Cow::Borrowed("2 min")
            },
            &renderer
        ),
        []
    );
    assert_eq!(
        check::<(), _>(
            &SentLine {
                words: Cow::Borrowed("Allowing…")
            },
            &renderer
        ),
        []
    );
    assert_eq!(
        check::<(), _>(
            &MutedText {
                text: Cow::Borrowed("Settled elsewhere"),
                style: TextStyle::Interface,
            },
            &renderer
        ),
        []
    );
}

/// Pressing Allow on request 1, replacing it with request 2 before releasing,
/// must send nothing: request 2's Allow never saw the press begin.
#[test]
fn press_begun_on_one_request_and_ended_on_the_next_answers_nothing() {
    let current = Rc::new(Cell::new(1_u32));
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let id = current.get();
            let place =
                RequestPlace::new("ask", Some(open_card(id, "echo test", "1 min"))).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };

    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    // Find Allow's centre via layout boxes
    let part = RequestPlace::new("ask", Some(open_card(1, "echo test", "1 min"))).into_part();
    let boxes = boxes_in(&part, room.width, room.height);
    let allow = part_box(&boxes, "answer-Allow").center();

    // Mouse down on request 1
    let _ = window.point(&view, allow);
    let sent = window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
    );
    assert!(sent.is_empty());

    // Request 2 replaces request 1 before release
    current.set(2);
    window.frame(&view, Instant::now());

    // Release must answer neither request 1 nor request 2
    let sent = window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))],
    );
    assert!(
        sent.is_empty(),
        "release after replacement must not answer: {sent:?}"
    );
}

/// A 50 ms empty gap between request 1 and request 2 keeps the 200 ms settle
/// rule active, and a double click from request 1 does not answer request 2.
/// Changing `since` alone does not trigger settling.
#[test]
fn fifty_ms_gap_replacement_double_click_and_since_change() {
    let current = Rc::new(RefCell::new(Some((1_u32, "1 min"))));
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let card = current
                .borrow()
                .map(|(id, since)| open_card(id, "cargo test --locked", since));
            let place = RequestPlace::new("ask", card).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };

    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    let part =
        RequestPlace::new("ask", Some(open_card(1, "cargo test --locked", "1 min"))).into_part();
    let allow = part_box(&boxes_in(&part, room.width, room.height), "answer-Allow").center();

    // First request is answered immediately (no 200 ms delay on first draw)
    window.frame(&view, Instant::now());
    assert_eq!(
        window.press(&view, allow, mouse::Button::Left),
        [Msg::Answered(1, Reply::Allow)]
    );

    // Changing `since` ("1 min" -> "2 min") is the same request: answered at once
    *current.borrow_mut() = Some((1, "2 min"));
    window.frame(&view, Instant::now());
    window.pass(ms(20));
    assert_eq!(
        window.press(&view, allow, mouse::Button::Left),
        [Msg::Answered(1, Reply::Allow)]
    );

    // Wait past double-click window, then withdraw request 1 for 50 ms, then show request 2
    window.pass(ms(400));
    *current.borrow_mut() = None;
    window.frame(&view, Instant::now());
    window.pass(ms(50));
    *current.borrow_mut() = Some((2, "0 min"));
    window.frame(&view, Instant::now());

    // 140 ms later (190 ms since request 1 left): still refused
    window.pass(ms(140));
    assert!(
        window.press(&view, allow, mouse::Button::Left).is_empty(),
        "must refuse at 190 ms after previous left across 50 ms gap"
    );

    // 20 ms later (210 ms since request 1 left, but only 20 ms since refused click 1):
    // still refused as the second click of a double click
    window.pass(ms(20));
    assert!(
        window.press(&view, allow, mouse::Button::Left).is_empty(),
        "second click of double click after refused click 1 must be refused"
    );

    // Past 300 ms after refused click 1: deliberate click answers request 2
    window.pass(ms(300));
    assert_eq!(
        window.press(&view, allow, mouse::Button::Left),
        [Msg::Answered(2, Reply::Allow)]
    );
}

/// Over clickable content (`over_content()`), a first request appearing over
/// an empty place waits 200 ms.
#[test]
fn over_content_waits_for_first_request() {
    let current = Rc::new(Cell::new(None::<u32>));
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let card = current.get().map(|id| open_card(id, "cargo test", "0 min"));
            let place = RequestPlace::new("ask", card).over_content().into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };

    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    let part = RequestPlace::new("ask", Some(open_card(1, "cargo test", "0 min"))).into_part();
    let allow = part_box(&boxes_in(&part, room.width, room.height), "answer-Allow").center();

    // Draw empty over page first
    window.frame(&view, Instant::now());
    window.pass(ms(500));

    // Request arrives over the page
    current.set(Some(1));
    window.frame(&view, Instant::now());
    window.pass(ms(100));
    assert!(window.press(&view, allow, mouse::Button::Left).is_empty());

    // After settling and past the refused click's 300 ms window, click succeeds
    window.pass(ms(310));
    assert_eq!(
        window.press(&view, allow, mouse::Button::Left),
        [Msg::Answered(1, Reply::Allow)]
    );
}

/// Focus inside request 1 lands on the frame when request 2 takes its place:
/// a second Enter grants nothing, Tab enters request 2's first control, and
/// an unfocused frame is never a Tab stop (nor steals focus from elsewhere).
#[test]
fn focus_catches_on_frame_second_enter_grants_nothing_and_tab_enters_next() {
    let current = Rc::new(Cell::new(1_u32));
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let id = current.get();
            let before = ActionButton::secondary("Before", Msg::Outside).named("before");
            let place =
                RequestPlace::new("ask", Some(open_card(id, "echo one", "1 min"))).into_part();
            let page = column(Kind::GroupRelated, [before, place]).grows();
            stages(Vec::<Part<'static, Msg>>::new(), page).into()
        }
    };

    let mut window = Mounted::new(Size::new(380.0, 360.0));
    window.frame(&view, Instant::now());

    // Tab 1 -> Before button (never steals focus when card is present)
    let _ = window.tab(&view, false);
    assert_eq!(window.key(&view, Named::Enter), [Msg::Outside]);

    // Tab 2 -> straight to request 1's Allow (the frame is NO Tab stop at rest)
    let _ = window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(1, Reply::Allow)]
    );

    // Request 2 replaces request 1 while focus was inside request 1
    current.set(2);
    window.frame(&view, Instant::now());

    // A second Enter hits the frame and grants NOTHING
    assert!(
        window.key(&view, Named::Enter).is_empty(),
        "second Enter on frame must grant nothing"
    );

    // Next Tab goes straight to request 2's first control (Allow)
    let _ = window.tab(&view, false);
    let mut held = crate::window::fixture::key_down(Named::Enter);
    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut held {
        *repeat = true;
    }
    assert!(window.send(&view, &[held]).is_empty());
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(2, Reply::Allow)]
    );

    // New request arriving while focus is elsewhere (on Before) never steals focus (K7)
    let _ = window.tab(&view, true); // Shift+Tab back to Before
    assert_eq!(window.key(&view, Named::Enter), [Msg::Outside]);
    current.set(3);
    window.frame(&view, Instant::now());
    assert_eq!(window.key(&view, Named::Enter), [Msg::Outside]);
}

/// Scrolling request 1's command down and then replacing it with request 2
/// shows request 2's command from its very beginning (offset 0).
#[test]
fn next_command_starts_from_its_beginning_when_first_was_scrolled() {
    let long: String = (1..=60)
        .map(|i| format!("cargo test --locked check_{i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let current = Rc::new(Cell::new(1_u32));
    let view = {
        let current = current.clone();
        let long = long.clone();
        move || -> Element<'static, Msg> {
            let id = current.get();
            let place =
                RequestPlace::new("ask", Some(open_card(id, long.clone(), "1 min"))).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };

    let mut window = Mounted::new(Size::new(360.0, 420.0));
    window.frame(&view, Instant::now());

    // Focus inside the place, then scroll request 1's command down with PageDown
    let _ = window.tab(&view, false);
    let _ = window.key(&view, Named::PageDown);
    let mut offsets = ScrollOffsets::default();
    window.operate(&view, &mut offsets);
    assert!(
        offsets.0.iter().any(|&y| y > 0.0),
        "request 1 should have scrolled: {offsets:?}"
    );

    // Replace with request 2: scroll offset must be back at 0.0
    current.set(2);
    window.frame(&view, Instant::now());
    let mut after = ScrollOffsets::default();
    window.operate(&view, &mut after);
    assert!(
        after.0.iter().all(|&y| y == 0.0),
        "request 2 must begin at top: {after:?}"
    );
}

/// A typed answer uses a `Field` body with a disabled `ActionButton` until text
/// is present; Enter in the field sends nothing by itself, and replacing the
/// request resets focus/caret without passing a half-typed answer over.
#[test]
fn typed_answer_field_and_no_carry_over_on_replacement() {
    let draft_a: &'static ShortTextBox<()> =
        Box::leak(Box::new(ShortTextBox::starting_with("partial answer")));
    let draft_b: &'static ShortTextBox<()> = Box::leak(Box::new(ShortTextBox::new()));
    let current = Cell::new(1_u32);

    let view = || -> Element<'static, Msg> {
        let id = current.get();
        let text_box = if id == 1 { draft_a } else { draft_b };
        let empty = text_box.value().trim().is_empty();
        let field = Field::new("Reason", TextEntry::new(text_box, Msg::Draft));
        let card = RequestCard::new(id, "Harbour master", "1 min")
            .subtitle("asks why")
            .body(field)
            .open(
                [
                    ActionButton::primary("Send", Reply::Allow)
                        .disabled(empty.then_some("Type a reason first")),
                    ActionButton::secondary("Cancel", Reply::Deny),
                ],
                Msg::Answered,
            );
        let place = RequestPlace::new("ask", Some(card)).into_part();
        stages(Vec::<Part<'static, Msg>>::new(), place).into()
    };

    let mut window = Mounted::new(Size::new(380.0, 320.0));
    window.frame(&view, Instant::now());

    // Tab into request 1's text field; Enter in the field gives nothing by itself
    let _ = window.tab(&view, false);
    assert!(window.key(&view, Named::Enter).is_empty());

    // Switch to request 2 (empty draft): focus catches on frame, Enter grants nothing,
    // and request 2's Send button is disabled with its reason
    current.set(2);
    window.frame(&view, Instant::now());
    assert!(window.key(&view, Named::Enter).is_empty());
    // Tab to request 2's text field, then Tab past disabled Send? Send is disabled so
    // Tab goes to Cancel; clicking Send sends nothing.
    let _ = window.tab(&view, false); // text field
    assert!(window.key(&view, Named::Enter).is_empty());
}

/// Across open, sent, not_known and settled, the card keeps its header/body
/// place and the answers row stays at least `control_height()` tall so nothing
/// jumps. `.problem` sits between the body and the answers.
#[test]
fn four_states_keep_height_and_problem_stands_between_body_and_answers() {
    let cmd = "cargo test --locked -p household-widgets";
    let measure = |card: ReadyRequest<'static, u32, Msg>| {
        let part = RequestPlace::new("ask", Some(card)).into_part();
        let view = stages(Vec::<Part<'_, Msg>>::new(), part.clone());
        assert_eq!(view.problems(&renderer(), Size::new(360.0, 420.0)), []);
        boxes_in(&part, 360.0, 420.0)
    };

    let open = measure(open_card(1, cmd, "2 min").into());
    let sent = measure(
        RequestCard::new(1, "Check the harbour charts", "2 min")
            .subtitle("asks to run")
            .icon(quill())
            .body(CommandBox::new(cmd))
            .sent("Allowing…"),
    );
    let not_known = measure(
        RequestCard::new(1, "Check the harbour charts", "2 min")
            .subtitle("asks to run")
            .icon(quill())
            .body(CommandBox::new(cmd))
            .not_known("No reply yet", Msg::AskAgain(1)),
    );
    let settled = measure(
        RequestCard::new(1, "Check the harbour charts", "2 min")
            .subtitle("asks to run")
            .icon(quill())
            .body(CommandBox::new(cmd))
            .settled("Allowed elsewhere"),
    );
    let with_problem = measure(
        open_card(1, cmd, "2 min")
            .problem(Some("Could not reach the build server"))
            .into(),
    );

    let open_h = part_box(&open, "answers").height;
    assert_eq!(open_h, control_height());
    assert_eq!(part_box(&sent, "answers").height, open_h);
    assert_eq!(part_box(&not_known, "answers").height, open_h);
    assert_eq!(part_box(&settled, "answers").height, open_h);
    assert_eq!(part_box(&open, "ask").height, part_box(&sent, "ask").height);
    assert_eq!(
        part_box(&open, "ask").height,
        part_box(&settled, "ask").height
    );

    // `.problem` stands strictly between body and answers
    let body_b = part_box(&with_problem, "body");
    let prob_b = part_box(&with_problem, "problem");
    let ans_b = part_box(&with_problem, "answers");
    assert!(prob_b.y >= body_b.y + body_b.height);
    assert!(ans_b.y >= prob_b.y + prob_b.height);
}

/// Right-clicking a `CommandBox::copy` inside `RequestCard` opens Copy, writes
/// the full command to the clipboard and sends its message; `not_known`'s
/// "Ask again" button sends its retry message.
#[test]
fn command_copy_and_not_known_ask_again_work_inside_request_card() {
    let full = "cargo test --locked -p household-widgets --lib view_request_card";
    let is_not_known = Rc::new(Cell::new(false));
    let view = {
        let is_not_known = is_not_known.clone();
        move || -> Element<'static, Msg> {
            let ready: ReadyRequest<'static, u32, Msg> = if is_not_known.get() {
                RequestCard::new(1_u32, "Check the harbour charts", "2 min")
                    .subtitle("asks to run")
                    .icon(quill())
                    .body(CommandBox::new(full).copy(Msg::Copied))
                    .not_known("No reply yet", Msg::AskAgain(1))
            } else {
                RequestCard::new(1_u32, "Check the harbour charts", "2 min")
                    .subtitle("asks to run")
                    .icon(quill())
                    .body(CommandBox::new(full).copy(Msg::Copied))
                    .open(
                        [ActionButton::primary("Allow", Reply::Allow)],
                        Msg::Answered,
                    )
                    .into()
            };
            let place = RequestPlace::new("ask", Some(ready)).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };

    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    // Find command box centre (without .copy menu declaration)
    let layout_part = RequestPlace::new("ask", Some(open_card(1, full, "2 min"))).into_part();
    let body_center = part_box(&boxes_in(&layout_part, room.width, room.height), "body").center();

    // Right-click on the command box, press Enter on Copy
    let _ = window.press(&view, body_center, mouse::Button::Right);
    let _ = window.key(&view, Named::ArrowDown);
    let sent = window.key(&view, Named::Enter);
    assert_eq!(sent, [Msg::Copied]);
    assert_eq!(window.copied.0.as_deref(), Some(full));

    // Switch to `not_known` and press "Ask again" via keyboard
    is_not_known.set(true);
    window.frame(&view, Instant::now());
    let _ = window.tab(&view, false);
    assert_eq!(window.key(&view, Named::Enter), [Msg::AskAgain(1)]);
}

/// L7 / Q4: Answers and waiting-behind count stay in sight with a 60-line
/// command AND with a 60-line title, at 260×260, at both interface sizes 14
/// and 18, and inside an unbounded scrolling column without any cap argument.
#[test]
fn answers_and_count_stay_in_sight_at_260x260_sizes_14_and_18_and_in_scroller() {
    let long_cmd: String = (1..=60)
        .map(|i| format!("cargo test --locked line_{i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let long_title: String = (1..=60)
        .map(|i| format!("Agent task description line {i:02}"))
        .collect::<Vec<_>>()
        .join("\n");

    for size in [InterfaceSize::Fourteen, InterfaceSize::Eighteen] {
        let _size = WithInterfaceSize::set(size);
        for (case, title, cmd) in [
            (
                "60-line command",
                "Check the harbour charts",
                long_cmd.as_str(),
            ),
            ("60-line title", long_title.as_str(), "echo ok"),
            ("both 60 lines", long_title.as_str(), long_cmd.as_str()),
        ] {
            let make_place = || {
                let card = RequestCard::new(1_u32, title, "2 min")
                    .subtitle("asks to run")
                    .icon(quill())
                    .body(CommandBox::new(cmd))
                    .waiting_behind(2)
                    .open(
                        [
                            ActionButton::primary("Allow", Reply::Allow),
                            ActionButton::secondary("Deny", Reply::Deny),
                            ActionButton::secondary("Always allow", Reply::Always),
                        ],
                        Msg::Answered,
                    );
                RequestPlace::new("ask", Some(card)).into_part()
            };

            // 1. Tight 260x260 panel
            let room = Size::new(260.0, 260.0);
            let view = stages(Vec::<Part<'_, Msg>>::new(), make_place());
            let problems = view.problems(&renderer(), room);
            assert!(
                problems.is_empty(),
                "{size:?} {case} at 260x260 had problems: {problems:#?}"
            );
            let boxes = view.shown(&renderer(), room).boxes();
            let answers = part_box(&boxes, "answers");
            let behind = part_box(&boxes, "behind");
            assert!(
                answers.y + answers.height <= room.height,
                "{size:?} {case}: answers overflow 260x260: {answers:?}"
            );
            assert!(
                behind.y + behind.height <= room.height,
                "{size:?} {case}: behind overflows 260x260: {behind:?}"
            );

            // 2. Inside an unbounded scrolling column (like a conversation):
            //    body & title cap themselves automatically without being asked
            let in_column = scroller(column(Kind::GroupRelated, [make_place()]).grows())
                .into_part()
                .named("feed");
            let col_room = Size::new(360.0, 600.0);
            let col_view = stages(Vec::<Part<'_, Msg>>::new(), in_column);
            assert_eq!(
                col_view.problems(&renderer(), col_room),
                [],
                "{size:?} {case} in scroller"
            );
            let col_boxes = col_view.shown(&renderer(), col_room).boxes();
            let ask_box = part_box(&col_boxes, "ask");
            assert!(
                ask_box.height < 520.0,
                "{size:?} {case}: card in scrolling column must stay bounded (got {})",
                ask_box.height
            );
        }
    }
}

/// Finding 1: a named `RequestPlace` keeps its guard across both sibling
/// insertions/removals before it and stage changes as request 2 replaces 1.
#[test]
fn finding_1_named_place_keeps_guard_across_sibling_and_stage_changes() {
    // Part A: sibling before the place disappears as request 2 replaces request 1
    let state = Rc::new(Cell::new((true, 1_u32)));
    let view = {
        let state = state.clone();
        move || -> Element<'static, Msg> {
            let (has_banner, id) = state.get();
            let place =
                RequestPlace::new("ask", Some(open_card(id, "echo one", "1 min"))).into_part();
            let mut items = Vec::new();
            if has_banner {
                items.push(Label::new("Notice above").into_part());
            }
            items.push(place);
            stages(
                Vec::<Part<'static, Msg>>::new(),
                column(Kind::GroupRelated, items).grows(),
            )
            .into()
        }
    };
    let room = Size::new(360.0, 340.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    // Measure where Allow stands after the banner is removed, and verify request 1 covered it
    let without_banner = column(
        Kind::GroupRelated,
        [RequestPlace::new("ask", Some(open_card(2, "echo one", "1 min"))).into_part()],
    )
    .grows();
    let allow_after = part_box(
        &boxes_in(&without_banner, room.width, room.height),
        "answer-Allow",
    )
    .center();
    let with_banner = column(
        Kind::GroupRelated,
        [
            Label::new("Notice above").into_part(),
            RequestPlace::new("ask", Some(open_card(1, "echo one", "1 min"))).named("card1"),
        ],
    )
    .grows();
    let card1 = part_box(&boxes_in(&with_banner, room.width, room.height), "card1");
    assert!(
        card1.contains(allow_after),
        "allow_after {allow_after:?} must lie over card1 {card1:?}"
    );

    // Sibling disappears at the same time request 2 replaces request 1
    state.set((false, 2));
    window.frame(&view, Instant::now());
    window.pass(ms(100));
    assert!(
        window
            .press(&view, allow_after, mouse::Button::Left)
            .is_empty(),
        "guard must survive sibling removal before RequestPlace"
    );
    window.pass(ms(310));
    assert_eq!(
        window.press(&view, allow_after, mouse::Button::Left),
        [Msg::Answered(2, Reply::Allow)]
    );

    // Part B: stage switches from wide to narrow as request 2 replaces request 1
    let req = Rc::new(Cell::new(1_u32));
    let staged_parts = |id: u32| {
        let cmd = if id == 1 {
            "echo one\necho two"
        } else {
            "echo two"
        };
        let place = RequestPlace::new("ask", Some(open_card(id, cmd, "1 min"))).into_part();
        let wide = row(
            Kind::GroupRelated,
            [
                place.clone(),
                ActionButton::secondary("Wide side panel label", Msg::Outside).into_part(),
            ],
        )
        .grows();
        let narrow = column(Kind::GroupRelated, [place]).grows();
        stages([wide], narrow)
    };
    assert_eq!(
        staged_parts(1)
            .shown(&renderer(), Size::new(560.0, 300.0))
            .stage(),
        Some(0),
        "wide room must pick stage 0"
    );
    assert_eq!(
        staged_parts(2)
            .shown(&renderer(), Size::new(260.0, 300.0))
            .stage(),
        Some(1),
        "narrow room must switch to stage 1"
    );

    let staged_view = {
        let req = req.clone();
        move || -> Element<'static, Msg> { staged_parts(req.get()).into() }
    };
    let mut staged = Mounted::new(Size::new(560.0, 300.0));
    staged.frame(&staged_view, Instant::now());

    // Find a button in narrow stage 1 that overlaps card 1 in wide stage 0
    let wide_boxes = staged_parts(1)
        .shown(&renderer(), Size::new(560.0, 300.0))
        .boxes();
    let card1_wide = part_box(&wide_boxes, "header");
    let card1_ans = part_box(&wide_boxes, "answers");
    let card1_wide = Rectangle {
        x: card1_wide.x.min(card1_ans.x),
        y: card1_wide.y,
        width: card1_wide.width.max(card1_ans.width),
        height: (card1_ans.y + card1_ans.height) - card1_wide.y,
    };
    let narrow_boxes = staged_parts(2)
        .shown(&renderer(), Size::new(260.0, 300.0))
        .boxes();
    let allow_narrow = part_box(&narrow_boxes, "answer-Allow");
    let target = allow_narrow.center();
    assert!(
        card1_wide.contains(target),
        "target {target:?} must lie over wide card1 {card1_wide:?}"
    );

    // Resize to narrow stage at the exact moment request 2 replaces request 1
    staged.resize(Size::new(260.0, 300.0));
    req.set(2);
    staged.frame(&staged_view, Instant::now());
    staged.pass(ms(100));
    assert!(
        staged
            .press(&staged_view, target, mouse::Button::Left)
            .is_empty(),
        "guard must survive stage switch as request 2 replaces request 1"
    );
    staged.pass(ms(310));
    assert_eq!(
        staged.press(&staged_view, target, mouse::Button::Left),
        [Msg::Answered(2, Reply::Allow)]
    );
}

/// Finding 2: at 260 wide, held at the bottom, `"1 more request waits"` lifts
/// the answers so `"Always allow"` lands where `"Allow"` stood; a press there
/// within 200 ms is refused.
#[test]
fn finding_2_shifted_answer_under_pointer_is_refused() {
    let behind = Rc::new(Cell::new(0_usize));
    let build = |waiting: usize| -> Part<'static, Msg> {
        let card = RequestCard::new(1_u32, "Check the harbour charts", "2 min")
            .subtitle("asks to run")
            .icon(quill())
            .body(CommandBox::new("echo ok"))
            .waiting_behind(waiting)
            .open(
                [
                    ActionButton::primary("Allow", Reply::Allow),
                    ActionButton::secondary("Deny", Reply::Deny),
                    ActionButton::secondary("Always allow", Reply::Always),
                ],
                Msg::Answered,
            );
        let top_filler = scroller(Label::new("History").into_part())
            .ranges_from(Extent::lines(1))
            .into_part()
            .grows();
        column(
            Kind::GroupRelated,
            [top_filler, RequestPlace::new("ask", Some(card)).into_part()],
        )
        .grows()
    };

    let room = Size::new(260.0, 420.0);
    let before_boxes = boxes_in(&build(0), room.width, room.height);
    let after_boxes = boxes_in(&build(1), room.width, room.height);
    let allow_before = part_box(&before_boxes, "answer-Allow");
    let always_after = part_box(&after_boxes, "answer-Always allow");
    // Find a point inside both Allow (before) and Always allow (after)
    let x = allow_before.x.max(always_after.x) + 12.0;
    let y_top = allow_before.y.max(always_after.y);
    let y_bot = (allow_before.y + allow_before.height).min(always_after.y + always_after.height);
    assert!(
        y_bot > y_top + 1.0,
        "Always allow ({always_after:?}) must overlap Allow ({allow_before:?}) after lifting"
    );
    let overlap = Point::new(x, (y_top + y_bot) * 0.5);

    let view = {
        let behind = behind.clone();
        move || -> Element<'static, Msg> {
            stages(Vec::<Part<'static, Msg>>::new(), build(behind.get())).into()
        }
    };
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    // Now a second request queues behind this one, lifting the answers
    behind.set(1);
    window.frame(&view, Instant::now());
    window.pass(ms(50));
    assert!(
        window.press(&view, overlap, mouse::Button::Left).is_empty(),
        "press where Allow stood 50 ms ago must not trigger shifted Always allow"
    );

    // After settling and past the refused click's 300 ms double-click window
    window.pass(ms(310));
    assert_eq!(
        window.press(&view, overlap, mouse::Button::Left),
        [Msg::Answered(1, Reply::Always)]
    );
}

/// Finding 3: answers are named by label, never by index; changing the answer
/// list under the same request key while a button is held sends nothing on
/// release.
#[test]
fn finding_3_reordered_answers_while_held_do_not_send_wrong_answer() {
    let swapped = Rc::new(Cell::new(false));
    let build = |swap: bool| -> Part<'static, Msg> {
        let answers = if swap {
            vec![
                ActionButton::secondary("Deny", Reply::Deny),
                ActionButton::primary("Allow", Reply::Allow),
            ]
        } else {
            vec![
                ActionButton::primary("Allow", Reply::Allow),
                ActionButton::secondary("Deny", Reply::Deny),
            ]
        };
        let card = RequestCard::new(1_u32, "Check the harbour charts", "1 min")
            .subtitle("asks to run")
            .body(CommandBox::new("echo ok"))
            .open(answers, Msg::Answered);
        RequestPlace::new("ask", Some(card)).into_part()
    };
    let view = {
        let swapped = swapped.clone();
        move || -> Element<'static, Msg> {
            stages(Vec::<Part<'static, Msg>>::new(), build(swapped.get())).into()
        }
    };

    let room = Size::new(360.0, 260.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    let ans_row = part_box(&boxes_in(&build(false), room.width, room.height), "answers");
    let allow_pt = Point::new(ans_row.x + 24.0, ans_row.center_y());
    let _ = window.point(&view, allow_pt);
    assert!(
        window
            .send(
                &view,
                &[Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left
                ))],
            )
            .is_empty()
    );

    // Same request key, Deny now stands at position 0 where Allow was held
    swapped.set(true);
    window.frame(&view, Instant::now());
    let sent = window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))],
    );
    assert!(
        sent.is_empty(),
        "releasing after answers swapped under same key must send nothing: {sent:?}"
    );
}

#[test]
fn a_refused_down_cancels_an_earlier_press_whose_release_was_taken() {
    let extra = Cell::new(false);
    let build = |extra| {
        let card = open_card(1, if extra { "one\ntwo\nthree" } else { "one" }, "1 min");
        RequestPlace::new("ask", Some(card)).into_part()
    };
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build(extra.get())).into();
    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    let button = |extra| {
        part_box(
            &boxes_in(&build(extra), room.width, room.height),
            "answer-Allow",
        )
        .center()
    };
    window.frame(&view, Instant::now());
    window.point(&view, button(false));
    window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
    );
    // An overlay took the release. The answer has moved since then.
    extra.set(true);
    window.point(&view, button(true));
    assert_ne!(button(false), button(true));
    assert_eq!(window.click(&view), []);
    window.frame(&view, Instant::now());
    window.pass(ms(310));
    assert_eq!(window.click(&view), [Msg::Answered(1, Reply::Allow)]);
}

#[test]
fn batched_fingers_use_their_own_positions_and_only_their_own_lifts() {
    let build = || RequestPlace::new("ask", Some(open_card(1, "one", "1 min"))).into_part();
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build()).into();
    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    let boxes = boxes_in(&build(), room.width, room.height);
    let allow = part_box(&boxes, "answer-Allow").center();
    let deny = part_box(&boxes, "answer-Deny").center();
    window.frame(&view, Instant::now());
    window.point(&view, allow);
    let down = |n, position| {
        Event::Touch(touch::Event::FingerPressed {
            id: touch::Finger(n),
            position,
        })
    };
    let up = |n, position| {
        Event::Touch(touch::Event::FingerLifted {
            id: touch::Finger(n),
            position,
        })
    };
    assert_eq!(
        window.send_at_once(
            &view,
            &[down(1, deny), down(2, allow), up(2, deny), up(1, deny)]
        ),
        [Msg::Answered(1, Reply::Deny)]
    );
}

#[test]
fn an_unequal_request_with_the_same_hash_inherits_no_press_or_focus() {
    #[derive(Clone, PartialEq, Eq)]
    struct Key(u32);
    impl Hash for Key {
        fn hash<H: Hasher>(&self, _: &mut H) {}
    }
    let id = Cell::new(1);
    let build = || {
        let card = RequestCard::new(Key(id.get()), "Builder", "now").open(
            [ActionButton::primary("Allow", Reply::Allow)],
            |key, reply| Msg::Answered(key.0, reply),
        );
        RequestPlace::new("ask", Some(card)).into_part()
    };
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build()).into();
    let mut window = Mounted::new(Size::new(360.0, 300.0));
    let at = part_box(&boxes_in(&build(), 360.0, 300.0), "answer-Allow").center();
    window.frame(&view, Instant::now());
    window.point(&view, at);
    window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
    );
    id.set(2);
    window.frame(&view, Instant::now());
    assert_eq!(
        window.send(
            &view,
            &[Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left
            ))]
        ),
        []
    );
    assert_eq!(window.click(&view), []);
    window.pass(ms(310));
    assert_eq!(window.click(&view), [Msg::Answered(2, Reply::Allow)]);
    window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(2, Reply::Allow)]
    );
    id.set(3);
    assert_eq!(window.key(&view, Named::Enter), []);
}

#[test]
fn a_changed_reply_or_newly_enabled_answer_must_be_seen_first() {
    let enabled = Cell::new(false);
    let changed = Cell::new(false);
    let build = || {
        let reply = if changed.get() {
            Reply::Always
        } else {
            Reply::Allow
        };
        let button = ActionButton::primary("Send", reply)
            .disabled((!enabled.get()).then_some("Type an answer"));
        let card = RequestCard::new(1_u32, "Builder", "now").open([button], Msg::Answered);
        RequestPlace::new("ask", Some(card)).into_part()
    };
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build()).into();
    let mut window = Mounted::new(Size::new(360.0, 300.0));
    let at = part_box(&boxes_in(&build(), 360.0, 300.0), "answer-Send").center();
    window.frame(&view, Instant::now());
    window.point(&view, at);
    enabled.set(true);
    assert_eq!(window.click(&view), []);
    window.frame(&view, Instant::now());
    window.pass(ms(310));
    window.send(
        &view,
        &[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))],
    );
    changed.set(true);
    assert_eq!(
        window.send(
            &view,
            &[Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left
            ))]
        ),
        []
    );
    assert_eq!(window.click(&view), []);
    window.frame(&view, Instant::now());
    window.pass(ms(310));
    assert_eq!(window.click(&view), [Msg::Answered(1, Reply::Always)]);
}

#[test]
fn removing_only_the_focused_answer_leaves_tab_at_the_card() {
    let first = Cell::new(true);
    let view = || {
        let before = ActionButton::secondary("Before", Msg::Outside).into_part();
        let card = RequestCard::new(1_u32, "Builder", "now").open(
            first
                .get()
                .then(|| ActionButton::primary("Allow", Reply::Allow))
                .into_iter()
                .chain([ActionButton::secondary("Deny", Reply::Deny)]),
            Msg::Answered,
        );
        stages(
            Vec::<Part<'static, Msg>>::new(),
            column(
                Kind::GroupRelated,
                [before, RequestPlace::new("ask", Some(card)).into_part()],
            )
            .grows(),
        )
        .into()
    };
    let mut window = Mounted::new(Size::new(360.0, 300.0));
    window.frame(&view, Instant::now());
    window.tab(&view, false);
    window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(1, Reply::Allow)]
    );
    first.set(false);
    window.frame(&view, Instant::now());
    assert_eq!(window.key(&view, Named::Enter), []);
    window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(1, Reply::Deny)]
    );
}

#[test]
fn scrolling_or_unclipping_an_answer_needs_a_drawing_but_no_delay() {
    use super::super::review_tests::Offsets;
    let build = || {
        let card = open_card(1, "line\n".repeat(30), "1 min");
        let place = RequestPlace::new("ask", Some(card)).into_part();
        scroller(column(Kind::GroupRelated, [place]).grows())
            .into_part()
            .named("feed")
    };
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build()).into();
    let room = Size::new(360.0, 260.0);
    let at = part_box(&boxes_in(&build(), room.width, room.height), "answer-Allow").center();
    assert!(at.y > room.height);
    for resize in [false, true] {
        let mut window = Mounted::new(room);
        window.frame(&view, Instant::now());
        let target = if resize {
            window.resize(Size::new(room.width, at.y + 60.0));
            at
        } else {
            window.operate(
                &view,
                &mut Offsets {
                    to: vec![0.0, 0.0, 1000.0],
                    found: vec![],
                },
            );
            let mut offsets = ScrollOffsets::default();
            window.operate(&view, &mut offsets);
            let by = *offsets.0.last().expect("outer scroller");
            assert!(by > 0.0 && by < at.y, "{offsets:?}");
            at - Vector::new(0.0, by)
        };
        window.point(&view, target);
        assert_eq!(window.click(&view), [], "resize={resize}");
        window.frame(&view, Instant::now());
        // A separate point on the button is outside the double-click radius.
        assert_eq!(
            window.press(&view, target + Vector::new(10.0, 0.0), mouse::Button::Left),
            [Msg::Answered(1, Reply::Allow)],
            "resize={resize}"
        );
    }
}

#[test]
fn a_redraw_timestamp_cannot_prolong_the_wait_for_a_deliberate_press() {
    let current = Cell::new(1);
    let build =
        || RequestPlace::new("ask", Some(open_card(current.get(), "one", "1 min"))).into_part();
    let view = || stages(Vec::<Part<'static, Msg>>::new(), build()).into();
    let mut window = Mounted::new(Size::new(360.0, 300.0));
    let at = part_box(&boxes_in(&build(), 360.0, 300.0), "answer-Allow").center();
    window.frame(&view, Instant::now());
    current.set(2);
    window.frame(&view, Instant::now() + Duration::from_secs(60));
    window.pass(ms(200));
    assert_eq!(
        window.press(&view, at, mouse::Button::Left),
        [Msg::Answered(2, Reply::Allow)]
    );
}

/// Finding 4: a request not yet drawn (from unseen or from an empty place)
/// cannot be answered by a pointer press between layout and its first draw.
#[test]
fn finding_4_unpainted_request_cannot_be_answered() {
    let room = Size::new(360.0, 260.0);
    let part = RequestPlace::new("ask", Some(open_card(1, "echo ok", "0 min"))).into_part();
    let allow = part_box(&boxes_in(&part, room.width, room.height), "answer-Allow").center();

    // Part A: fresh unseen place, press arrives before any RedrawRequested
    let view_a = || -> Element<'static, Msg> {
        let place = RequestPlace::new("ask", Some(open_card(1, "echo ok", "0 min"))).into_part();
        stages(Vec::<Part<'static, Msg>>::new(), place).into()
    };
    let mut window_a = Mounted::new(room);
    let _ = window_a.point(&view_a, allow);
    let sent = window_a.send(
        &view_a,
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
    );
    assert!(
        sent.is_empty(),
        "press before first draw from unseen must be refused: {sent:?}"
    );

    // Part B: drawn empty, then request arrives and press hits before it is drawn
    let current = Rc::new(Cell::new(None::<u32>));
    let view_b = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let card = current.get().map(|id| open_card(id, "echo ok", "0 min"));
            let place = RequestPlace::new("ask", card).into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };
    let mut window_b = Mounted::new(room);
    window_b.frame(&view_b, Instant::now());

    current.set(Some(1));
    let _ = window_b.point(&view_b, allow);
    let sent = window_b.send(
        &view_b,
        &[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ],
    );
    assert!(
        sent.is_empty(),
        "press before first draw from empty must be refused: {sent:?}"
    );

    // Once drawn and past the refused click's 300 ms window, clicking answers it
    window_b.frame(&view_b, Instant::now());
    window_b.pass(ms(310));
    assert_eq!(
        window_b.press(&view_b, allow, mouse::Button::Left),
        [Msg::Answered(1, Reply::Allow)]
    );
}

/// Finding 5: `CommandBox` scrolls by keyboard only when focus is inside the
/// `RequestPlace`; a list after the card keeps its arrow keys.
#[test]
fn finding_5_command_box_scrolls_by_key_only_when_focus_is_in_place() {
    let long: String = (1..=60)
        .map(|i| format!("cargo test --locked check_{i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let list_state = Rc::new(RefCell::new(ListState::new()));

    let view = {
        let long = long.clone();
        let list_state = list_state.clone();
        move || -> Element<'static, Msg> {
            let place =
                RequestPlace::new("ask", Some(open_card(1, long.clone(), "1 min"))).into_part();
            let width = ColumnWidth::between(measures::LABEL, measures::SEARCH);
            let after = list(&list_state.borrow(), Msg::List)
                .one_stop()
                .groups([Group::new(Kind::SettingsSection, "rows").items(
                    ["first", "second"],
                    |s| *s,
                    |s| ListRow::opens(s, Msg::OpenRow(s)).into_part(),
                )])
                .in_one_column(width)
                .ranges_from(Extent::lines(2))
                .up_to(Extent::lines(4))
                .grows()
                .named("after");
            stages(
                Vec::<Part<'static, Msg>>::new(),
                column(Kind::GroupRelated, [place, after]).grows(),
            )
            .into()
        }
    };

    let mut window = Mounted::new(Size::new(360.0, 560.0));
    window.frame(&view, Instant::now());

    // Tab past Allow, Deny, Always allow into the list after the card
    for _ in 0..4 {
        let _ = window.tab(&view, false);
    }
    // ArrowDown must go to the list (moving from "first" to "second"), not scroll CommandBox
    let msgs = window.key(&view, Named::ArrowDown);
    for msg in msgs {
        if let Msg::List(action) = msg {
            let _ = list_state.borrow_mut().update::<()>(action);
        }
    }
    let _ = window.key(&view, Named::PageDown);
    let mut offsets = ScrollOffsets::default();
    window.operate(&view, &mut offsets);
    assert_eq!(
        offsets.0.get(1),
        Some(&0.0),
        "the command follows the header and must not scroll: {offsets:?}"
    );
    assert_eq!(window.key(&view, Named::Enter), [Msg::OpenRow("second")]);

    // Shift+Tab back into the request place: now PageDown scrolls CommandBox
    let _ = window.tab(&view, true);
    let _ = window.key(&view, Named::PageDown);
    let mut scrolled = ScrollOffsets::default();
    window.operate(&view, &mut scrolled);
    assert!(
        scrolled.0.iter().any(|&y| y > 0.0),
        "CommandBox must scroll on PageDown once focus is in the place: {scrolled:?}"
    );
}

/// Finding 8: the place remembers it had focus across an empty gap until a
/// pointer press or focus elsewhere.
#[test]
fn finding_8_focus_remembered_across_empty_gap_until_press_or_focus_elsewhere() {
    let current = Rc::new(Cell::new(Some(1_u32)));
    let build = |id: Option<u32>| -> Part<'static, Msg> {
        let before = ActionButton::secondary("Before", Msg::Outside).named("before");
        let place =
            RequestPlace::new("ask", id.map(|id| open_card(id, "echo ok", "1 min"))).into_part();
        let after = ActionButton::secondary("After", Msg::After).named("after");
        column(Kind::GroupRelated, [before, place, after]).grows()
    };
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            stages(Vec::<Part<'static, Msg>>::new(), build(current.get())).into()
        }
    };

    let room = Size::new(360.0, 360.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    // Tab to Before, then into request 1's Allow
    let _ = window.tab(&view, false);
    assert_eq!(window.key(&view, Named::Enter), [Msg::Outside]);
    let _ = window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(1, Reply::Allow)]
    );

    // Part A: empty gap between request 1 and request 2 keeps focus on the place
    current.set(None);
    window.frame(&view, Instant::now());
    current.set(Some(2));
    window.frame(&view, Instant::now());
    assert!(
        window.key(&view, Named::Enter).is_empty(),
        "Enter on frame after empty gap must grant nothing"
    );
    let _ = window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(2, Reply::Allow)],
        "Tab after empty gap must enter request 2, not restart at Before"
    );

    // Part B: Tab while empty moves focus forward to After (not back to Before)
    current.set(None);
    window.frame(&view, Instant::now());
    let _ = window.tab(&view, false);
    assert_eq!(window.key(&view, Named::Enter), [Msg::After]);
    // Request 3 arrives while focus is on After: does not steal focus
    current.set(Some(3));
    window.frame(&view, Instant::now());
    assert_eq!(window.key(&view, Named::Enter), [Msg::After]);

    // Part C: pointer press elsewhere while empty clears remembered focus
    let _ = window.tab(&view, true); // Always allow
    let _ = window.tab(&view, true); // Deny
    let _ = window.tab(&view, true); // Allow
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Answered(3, Reply::Allow)]
    );
    current.set(None);
    window.frame(&view, Instant::now());
    let before_pt = part_box(&boxes_in(&build(None), room.width, room.height), "before").center();
    assert_eq!(
        window.press(&view, before_pt, mouse::Button::Left),
        [Msg::Outside]
    );
    current.set(Some(4));
    window.frame(&view, Instant::now());
    let _ = window.tab(&view, false);
    assert_eq!(
        window.key(&view, Named::Enter),
        [Msg::Outside],
        "after clicking elsewhere while empty, Tab starts from window start again"
    );
}

/// Touch presses respect the guard across replacement and answer once settled.
#[test]
fn touch_press_respects_guard_and_answers_once_settled() {
    let current = Rc::new(Cell::new(1_u32));
    let view = {
        let current = current.clone();
        move || -> Element<'static, Msg> {
            let place =
                RequestPlace::new("ask", Some(open_card(current.get(), "echo ok", "1 min")))
                    .into_part();
            stages(Vec::<Part<'static, Msg>>::new(), place).into()
        }
    };
    let room = Size::new(360.0, 260.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());

    let part = RequestPlace::new("ask", Some(open_card(1, "echo ok", "1 min"))).into_part();
    let allow = part_box(&boxes_in(&part, room.width, room.height), "answer-Allow").center();
    let tap = |window: &mut Mounted, finger: u64| {
        let id = touch::Finger(finger);
        let mut sent = window.finger(
            &view,
            touch::Event::FingerPressed {
                id,
                position: allow,
            },
        );
        sent.extend(window.finger(
            &view,
            touch::Event::FingerLifted {
                id,
                position: allow,
            },
        ));
        sent
    };

    // First drawn request answers on touch immediately
    assert_eq!(tap(&mut window, 1), [Msg::Answered(1, Reply::Allow)]);

    // The first tap must not mask a broken settling rule as a double click.
    window.pass(ms(400));
    current.set(2);
    window.frame(&view, Instant::now());
    window.pass(ms(100));
    assert!(
        tap(&mut window, 2).is_empty(),
        "touch on replaced request within 200 ms must be refused"
    );

    // After settling and double-click window, touch answers request 2
    window.pass(ms(310));
    assert_eq!(tap(&mut window, 3), [Msg::Answered(2, Reply::Allow)]);
}

/// Clicking directly on a disabled Send button in a typed-answer card sends
/// nothing.
#[test]
fn press_on_disabled_send_answers_nothing() {
    let draft: &'static ShortTextBox<()> = Box::leak(Box::new(ShortTextBox::new()));
    let build = || -> Part<'static, Msg> {
        let field = Field::new("Reason", TextEntry::new(draft, Msg::Draft));
        let card = RequestCard::new(1_u32, "Harbour master", "1 min")
            .subtitle("asks why")
            .body(field)
            .open(
                [
                    ActionButton::primary("Send", Reply::Allow).disabled("Type a reason first"),
                    ActionButton::secondary("Cancel", Reply::Deny),
                ],
                Msg::Answered,
            );
        RequestPlace::new("ask", Some(card)).into_part()
    };
    let view = move || -> Element<'static, Msg> {
        stages(Vec::<Part<'static, Msg>>::new(), build()).into()
    };

    let room = Size::new(360.0, 300.0);
    let mut window = Mounted::new(room);
    window.frame(&view, Instant::now());
    let send_pt = part_box(&boxes_in(&build(), room.width, room.height), "answer-Send").center();
    assert!(
        window.press(&view, send_pt, mouse::Button::Left).is_empty(),
        "pressing disabled Send must answer nothing"
    );
}

/// Finding 10: long words in `sent`, `not_known` and `settled` are capped and
/// `"Ask again"` keeps its room first even in a narrow 260×260 card.
#[test]
fn answers_row_words_are_capped_and_ask_again_keeps_its_room() {
    let long_words: String = (1..=40)
        .map(|i| format!("Detailed status explanation line {i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let room = Size::new(260.0, 260.0);

    let not_known = RequestPlace::new(
        "ask",
        Some(
            RequestCard::new(1_u32, "Builder", "2 min")
                .body(CommandBox::new("echo ok"))
                .not_known(long_words.as_str(), Msg::AskAgain(1)),
        ),
    )
    .into_part();
    let view = stages(Vec::<Part<'_, Msg>>::new(), not_known);
    assert_eq!(view.problems(&renderer(), room), []);
    let boxes = view.shown(&renderer(), room).boxes();
    let retry = part_box(&boxes, "ask-again");
    let answers = part_box(&boxes, "answers");
    assert!(
        retry.y + retry.height <= room.height,
        "Ask again must stay in sight at 260x260: {retry:?}"
    );
    assert!(
        answers.height < 140.0,
        "long not_known words must stay capped: {answers:?}"
    );
    // Ask again sits beside the words (keeps its room first) rather than below 40 lines
    assert!(
        retry.x > answers.x,
        "Ask again must stand beside the capped warning at 260 wide: retry={retry:?} answers={answers:?}"
    );

    for (label, card) in [
        (
            "sent",
            RequestCard::new(2_u32, "Builder", "2 min")
                .body(CommandBox::new("echo ok"))
                .sent(long_words.as_str()),
        ),
        (
            "settled",
            RequestCard::new(3_u32, "Builder", "2 min")
                .body(CommandBox::new("echo ok"))
                .settled(long_words.as_str()),
        ),
    ] {
        let place = RequestPlace::new("ask", Some(card)).into_part();
        let view = stages(Vec::<Part<'_, Msg>>::new(), place);
        assert_eq!(view.problems(&renderer(), room), [], "{label}");
        let ans = part_box(&view.shown(&renderer(), room).boxes(), "answers");
        assert!(
            ans.height < 140.0,
            "{label} words must stay capped: {ans:?}"
        );
    }
}

#[cfg(feature = "a11y")]
#[test]
fn an_accessibility_click_names_only_the_answer_that_was_announced() {
    use cosmic::iced::advanced::{Layout, layout};
    use iced_accessibility::accesskit::{Action, ActionRequest, NodeId, Role, TreeId};

    let renderer = renderer();
    let mut tree = Tree::empty();
    let room = Size::new(360.0, 300.0);
    let mut previous = None;
    for key in [1, 2] {
        let place = RequestPlace::new("ask", Some(open_card(key, "one", "1 min"))).into_part();
        let view = stages(Vec::<Part<'static, Msg>>::new(), place);
        let mut element: Element<'_, Msg> = view.into();
        tree.diff(&mut element);
        let node = element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, room),
        );
        let layout = Layout::new(&node);
        let nodes = element
            .as_widget()
            .a11y_nodes(layout, &tree, mouse::Cursor::Unavailable);
        let allow = nodes
            .children()
            .iter()
            .find(|n| n.node().role() == Role::Button && n.node().label() == Some("Allow"))
            .unwrap();
        let current = NodeId::from(allow.id().clone());
        let mut click = |target: NodeId| {
            let mut messages = Vec::new();
            let request = ActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: target,
                data: None,
            };
            element.as_widget_mut().update(
                &mut tree,
                &Event::A11y(Id::from(target.0), request),
                layout,
                mouse::Cursor::Unavailable,
                &renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(room),
            );
            messages
        };
        if let Some(old) = previous {
            assert_eq!(click(old), []);
        }
        assert_eq!(click(current), [Msg::Answered(key, Reply::Allow)]);
        previous = Some(current);
    }
}

#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_announces_request_and_each_state_once_politely() {
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, layout};
    use iced_accessibility::accesskit::{Live, Role};

    let mut tree = Tree::empty();
    let mut inspect = |place: RequestPlace<'static, u32, Msg>| {
        let mut element: Element<'_, Msg> =
            stages(Vec::<Part<'_, Msg>>::new(), place.into_part()).into();
        tree.diff(&mut element);
        let limits = layout::Limits::new(Size::ZERO, Size::new(360.0, 300.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer(), &limits);
        let told =
            element
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        (
            node.size(),
            told.root()
                .iter()
                .chain(told.children())
                .map(|node| {
                    (
                        iced_accessibility::accesskit::NodeId::from(node.id().clone()),
                        node.node().clone(),
                    )
                })
                .collect::<Vec<_>>(),
        )
    };

    // Empty place takes zero room and emits no AT nodes
    let empty_part = RequestPlace::<u32, Msg>::empty("empty").into_part();
    let empty_box = part_box(&boxes_in(&empty_part, 360.0, 300.0), "empty");
    assert_eq!(empty_box.size(), Size::ZERO);
    let (_, empty_nodes) = inspect(RequestPlace::empty("empty"));
    assert!(empty_nodes.is_empty());

    // Open request is a polite Group named by who asks + what for, quiet inside
    let (_, open_nodes) = inspect(RequestPlace::new(
        "ask",
        Some(open_card(7, "echo hi", "2 min")),
    ));
    let group_id = open_nodes[0].0;
    let group_label = open_nodes[0].1.label().map(str::to_owned);
    assert_eq!(open_nodes[0].1.role(), Role::Group);
    assert_eq!(open_nodes[0].1.live(), Some(Live::Polite));
    assert_eq!(
        group_label.as_deref(),
        Some("Check the harbour charts, asks to run")
    );
    let allow = open_nodes
        .iter()
        .find(|(_, n)| n.role() == Role::Button && n.label() == Some("Allow"))
        .expect("Allow button in AT tree");
    assert_eq!(allow.1.live(), Some(Live::Off));
    let allow_id = allow.0;

    // Each state change (failure, sent, not_known, settled) is announced once,
    // politely, with a stable id across `since` ticks, while the outer Group's
    // id and label stay identical so the request itself is not said again.
    let states = [
        (
            "problem",
            ReadyRequest::from(
                open_card(7, "echo hi", "2 min").problem(Some("Could not send the answer")),
            ),
            ReadyRequest::from(
                open_card(7, "echo hi", "3 min").problem(Some("Could not send the answer")),
            ),
            "Failed: Could not send the answer",
        ),
        (
            "sent",
            RequestCard::new(7_u32, "Check the harbour charts", "2 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .sent("Allowing…"),
            RequestCard::new(7_u32, "Check the harbour charts", "3 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .sent("Allowing…"),
            "Allowing…",
        ),
        (
            "not_known",
            RequestCard::new(7_u32, "Check the harbour charts", "2 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .not_known("The answer may not have arrived", Msg::AskAgain(7)),
            RequestCard::new(7_u32, "Check the harbour charts", "3 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .not_known("The answer may not have arrived", Msg::AskAgain(7)),
            "Warning: The answer may not have arrived",
        ),
        (
            "settled",
            RequestCard::new(7_u32, "Check the harbour charts", "2 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .settled("Allowed from another window"),
            RequestCard::new(7_u32, "Check the harbour charts", "3 min")
                .subtitle("asks to run")
                .body(CommandBox::new("echo hi"))
                .settled("Allowed from another window"),
            "Allowed from another window",
        ),
    ];

    for (name, at_2m, at_3m, expected_label) in states {
        let (_, nodes_2m) = inspect(RequestPlace::new("ask", Some(at_2m)));
        let (_, nodes_3m) = inspect(RequestPlace::new("ask", Some(at_3m)));
        assert_eq!(nodes_2m[0].0, group_id, "{name}: group id stays stable");
        assert_eq!(
            nodes_2m[0].1.label(),
            group_label.as_deref(),
            "{name}: group label stays unchanged so request is not said again"
        );
        // No assertive nodes anywhere
        assert!(
            nodes_2m
                .iter()
                .all(|(_, n)| n.live() != Some(Live::Assertive)),
            "{name}: announcements must be polite, never assertive"
        );
        let polite_2m: Vec<_> = nodes_2m[1..]
            .iter()
            .filter(|(_, n)| n.live() == Some(Live::Polite))
            .collect();
        let polite_3m: Vec<_> = nodes_3m[1..]
            .iter()
            .filter(|(_, n)| n.live() == Some(Live::Polite))
            .collect();
        assert_eq!(
            polite_2m.len(),
            1,
            "{name}: expected exactly one polite status node, got {polite_2m:?}"
        );
        assert_eq!(polite_2m[0].1.role(), Role::Status, "{name}");
        assert_eq!(polite_2m[0].1.label(), Some(expected_label), "{name}");
        assert_eq!(
            polite_2m[0].0, polite_3m[0].0,
            "{name}: status node id must stay stable across since ticks"
        );
    }
    let (_, next) = inspect(RequestPlace::new(
        "ask",
        Some(open_card(8, "echo hi", "1 min")),
    ));
    assert_ne!(next[0].0, group_id);
    let next_allow = next
        .iter()
        .find(|(_, n)| n.role() == Role::Button && n.label() == Some("Allow"))
        .unwrap()
        .0;
    assert_ne!(next_allow, allow_id);
}

/// Renders light and dark evidence sheets showing all states (open, one-line
/// command, open with problem, sent, not_known, settled, typed-answer field),
/// wide/340/260 widths, short and 60-line commands, one waiting behind, and
/// the tight 260×260 panel at both 14 px and 18 px interface sizes.
/// Writes `request-card-{light,dark}.ppm` into `HOUSEHOLD_EVIDENCE_DIR`.
#[test]
#[ignore = "evidence render"]
fn render_request_card_evidence() {
    use cosmic::iced::advanced::renderer::{Headless as _, Style};
    use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
    use cosmic::iced::{Color, Length};
    use cosmic::widget;

    let dir = std::path::PathBuf::from(
        std::env::var("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR"),
    );
    let one_line_cmd = "cargo check --locked";
    let short_cmd =
        "cargo test --locked -p household-widgets --lib view -- --nocapture 2>&1 | tail -40";
    let long_cmd: String = (1..=60)
        .map(|i| format!("cargo test --locked case_{i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let draft = ShortTextBox::<()>::new();

    let size = Size::new(1184.0_f32, 1190.0_f32);
    let px = Size::new(size.width as u32, size.height as u32);

    fn render_ui<'a>(
        build: impl Fn() -> Element<'a, Msg>,
        canvas: Size,
        theme: &cosmic::Theme,
        ground: Color,
    ) -> Vec<u8> {
        let mut renderer = renderer();
        let mut cache = Cache::default();
        let t0 = Instant::now();
        for step in [0_u64, 600] {
            let mut ui = UserInterface::build(build(), canvas, cache, &mut renderer);
            let _ = ui.update(
                &[Event::Window(window::Event::RedrawRequested(t0 + ms(step)))],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
            cache = ui.into_cache();
        }
        let mut ui = UserInterface::build(build(), canvas, cache, &mut renderer);
        let colour = theme.cosmic().on_bg_color().into();
        ui.draw(
            &mut renderer,
            theme,
            &Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            },
            mouse::Cursor::Unavailable,
        );
        renderer.screenshot(
            Size::new(canvas.width as u32, canvas.height as u32),
            1.0,
            ground,
        )
    }

    for (name, theme) in [
        ("light", cosmic::Theme::light()),
        ("dark", cosmic::Theme::dark()),
    ] {
        let ground_tone = crate::surface::filled(household_tones::Surface::SidePanel, &theme).fill;
        let ground = Color::from_rgb(ground_tone.r, ground_tone.g, ground_tone.b);

        let build = || -> Element<'_, Msg> {
            fn panel<'a>(width: f32, height: f32, part: Part<'a, Msg>) -> Element<'a, Msg> {
                let view: Element<'a, Msg> = stages(Vec::<Part<'a, Msg>>::new(), part).into();
                widget::container(view)
                    .width(Length::Fixed(width))
                    .height(Length::Fixed(height))
                    .into()
            }

            let open_with_behind = |id: u32| {
                RequestCard::new(id, "Check the harbour charts", "2 min")
                    .subtitle("asks to run")
                    .icon(quill())
                    .body(CommandBox::new(short_cmd))
                    .waiting_behind(1)
                    .open(
                        [
                            ActionButton::primary("Allow", Reply::Allow),
                            ActionButton::secondary("Deny", Reply::Deny),
                            ActionButton::secondary("Always allow", Reply::Always),
                        ],
                        Msg::Answered,
                    )
            };

            let open_340 = RequestPlace::new("open-340", Some(open_with_behind(1))).into_part();
            let one_line_340 =
                RequestPlace::new("one-line-340", Some(open_card(10, one_line_cmd, "1 min")))
                    .into_part();
            let open_260 = RequestPlace::new("open-260", Some(open_with_behind(2))).into_part();
            let long_340 =
                RequestPlace::new("long-340", Some(open_card(3, long_cmd.as_str(), "2 min")))
                    .into_part();

            let problem_340 = RequestPlace::new(
                "problem-340",
                Some(
                    open_card(4, short_cmd, "2 min")
                        .problem(Some("Could not send the answer to the build server")),
                ),
            )
            .into_part();

            let sent_340 = RequestPlace::new(
                "sent-340",
                Some(
                    RequestCard::new(5_u32, "Check the harbour charts", "2 min")
                        .subtitle("asks to run")
                        .icon(quill())
                        .body(CommandBox::new(short_cmd))
                        .sent("Allowing…"),
                ),
            )
            .into_part();

            let not_known_340 = RequestPlace::new(
                "not-known-340",
                Some(
                    RequestCard::new(6_u32, "Check the harbour charts", "2 min")
                        .subtitle("asks to run")
                        .icon(quill())
                        .body(CommandBox::new(short_cmd))
                        .not_known("The answer may not have arrived", Msg::AskAgain(6)),
                ),
            )
            .into_part();

            let settled_340 = RequestPlace::new(
                "settled-340",
                Some(
                    RequestCard::new(7_u32, "Check the harbour charts", "2 min")
                        .subtitle("asks to run")
                        .icon(quill())
                        .body(CommandBox::new(short_cmd))
                        .settled("Allowed from another window"),
                ),
            )
            .into_part();

            let typed_wide = RequestPlace::new(
                "typed-wide",
                Some(
                    RequestCard::new(8_u32, "Harbour master", "1 min")
                        .subtitle("asks for a reason")
                        .icon(quill())
                        .body(Field::new("Reason", TextEntry::new(&draft, Msg::Draft)))
                        .open(
                            [
                                ActionButton::primary("Send", Reply::Allow)
                                    .disabled("Type a reason first"),
                                ActionButton::secondary("Deny", Reply::Deny),
                            ],
                            Msg::Answered,
                        ),
                ),
            )
            .into_part();

            let tight_260 = RequestPlace::new(
                "tight-260-14",
                Some(
                    RequestCard::new(9_u32, "Check the harbour charts", "2 min")
                        .subtitle("asks to run")
                        .icon(quill())
                        .body(CommandBox::new(long_cmd.as_str()))
                        .waiting_behind(1)
                        .open(
                            [
                                ActionButton::primary("Allow", Reply::Allow),
                                ActionButton::secondary("Deny", Reply::Deny),
                                ActionButton::secondary("Always allow", Reply::Always),
                            ],
                            Msg::Answered,
                        ),
                ),
            )
            .into_part();

            let col1 = widget::column::with_children(vec![
                panel(340.0, 260.0, open_340),
                panel(340.0, 220.0, one_line_340),
                panel(340.0, 310.0, problem_340),
                panel(260.0, 320.0, open_260),
            ])
            .spacing(16);

            let col2 = widget::column::with_children(vec![
                panel(340.0, 390.0, long_340),
                panel(340.0, 230.0, sent_340),
                panel(340.0, 250.0, not_known_340),
                panel(340.0, 230.0, settled_340),
            ])
            .spacing(16);

            let col3 = widget::column::with_children(vec![
                panel(440.0, 240.0, typed_wide),
                panel(260.0, 260.0, tight_260),
            ])
            .spacing(16);

            widget::container(
                widget::row::with_children(vec![col1.into(), col2.into(), col3.into()]).spacing(16),
            )
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        };

        let mut pixels = {
            let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
            render_ui(build, size, &theme, ground)
        };

        // Render the 260×260 panel at interface size 18 and blit below the 14 px one.
        let tile = Size::new(260.0_f32, 260.0_f32);
        let tile_pixels = {
            let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
            let build_18 = || -> Element<'_, Msg> {
                let place = RequestPlace::new(
                    "tight-260-18",
                    Some(
                        RequestCard::new(11_u32, "Check the harbour charts", "2 min")
                            .subtitle("asks to run")
                            .icon(quill())
                            .body(CommandBox::new(long_cmd.as_str()))
                            .waiting_behind(1)
                            .open(
                                [
                                    ActionButton::primary("Allow", Reply::Allow),
                                    ActionButton::secondary("Deny", Reply::Deny),
                                    ActionButton::secondary("Always allow", Reply::Always),
                                ],
                                Msg::Answered,
                            ),
                    ),
                )
                .into_part();
                stages(Vec::<Part<'_, Msg>>::new(), place).into()
            };
            render_ui(build_18, tile, &theme, ground)
        };
        let (dx, dy) = (728_usize, 548_usize);
        let (tw, th) = (tile.width as usize, tile.height as usize);
        let sw = px.width as usize;
        for row in 0..th {
            let src = row * tw * 4;
            let dst = ((dy + row) * sw + dx) * 4;
            pixels[dst..dst + tw * 4].copy_from_slice(&tile_pixels[src..src + tw * 4]);
        }

        let mut ppm = format!("P6\n{} {}\n255\n", px.width, px.height).into_bytes();
        for pixel in pixels.as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        std::fs::write(dir.join(format!("request-card-{name}.ppm")), ppm).expect("write ppm");
    }
}
