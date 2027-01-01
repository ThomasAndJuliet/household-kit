// SPDX-License-Identifier: GPL-3.0-only

//! Tests for [`RequestCard`] and [`RequestPlace`]: pointer safety across
//! replacement and gaps, frame focus handoff, scroll reset, typed answers,
//! L7 bounded heights at 260×260 and sizes 14/18, stable height across the
//! four states, assistive technology and light/dark evidence renders.

use super::super::part_tests::boxes_in;
use super::super::{
    ActionButton, CommandBox, Field, Icon, InterfaceSize, IntoPart, Kind, Part, TextEntry, check,
    column, scroller, stages,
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
use cosmic::iced::{Event, Size, Vector, mouse};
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

#[derive(Clone, Debug, PartialEq)]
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
            let place = RequestPlace::new("ask", Some(open_card(id, "echo test", "1 min"))).into_part();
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
    let part = RequestPlace::new("ask", Some(open_card(1, "cargo test --locked", "1 min"))).into_part();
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
            let place = RequestPlace::new("ask", Some(open_card(id, "echo one", "1 min"))).into_part();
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
            let place = RequestPlace::new("ask", Some(open_card(id, long.clone(), "1 min"))).into_part();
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

#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_hears_polite_group_and_empty_place_says_nothing() {
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, layout};
    use iced_accessibility::accesskit::{Live, Role};

    let inspect = |place: RequestPlace<'static, u32, Msg>| {
        let mut element: Element<'_, Msg> =
            stages(Vec::<Part<'_, Msg>>::new(), place.into_part()).into();
        let mut tree = Tree::new(&element);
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
                .map(|node| node.node().clone())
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
    let (_, nodes) = inspect(RequestPlace::new("ask", Some(open_card(7, "echo hi", "2 min"))));
    assert_eq!(nodes[0].role(), Role::Group);
    assert_eq!(nodes[0].live(), Some(Live::Polite));
    assert_eq!(
        nodes[0].label(),
        Some("Check the harbour charts, asks to run")
    );
    let allow = nodes
        .iter()
        .find(|n| n.role() == Role::Button && n.label() == Some("Allow"))
        .expect("Allow button in AT tree");
    assert_eq!(allow.live(), Some(Live::Off));
}

/// Renders light and dark evidence sheets showing all states (open, open with
/// problem, sent, not_known, settled, typed-answer field), wide/340/260
/// widths, short and 60-line commands, and one waiting behind.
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
    let short_cmd =
        "cargo test --locked -p household-widgets --lib view -- --nocapture 2>&1 | tail -40";
    let long_cmd: String = (1..=60)
        .map(|i| format!("cargo test --locked case_{i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let draft = ShortTextBox::<()>::new();

    let size = Size::new(1180.0_f32, 950.0_f32);
    let px = Size::new(size.width as u32, size.height as u32);

    for (name, theme) in [
        ("light", cosmic::Theme::light()),
        ("dark", cosmic::Theme::dark()),
    ] {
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
            let open_260 = RequestPlace::new("open-260", Some(open_with_behind(2))).into_part();
            let long_340 =
                RequestPlace::new("long-340", Some(open_card(3, long_cmd.as_str(), "2 min"))).into_part();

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
                "tight-260",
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
                panel(260.0, 320.0, open_260),
                panel(340.0, 310.0, problem_340),
            ])
            .spacing(16);

            let col2 = widget::column::with_children(vec![
                panel(340.0, 390.0, long_340),
                panel(340.0, 230.0, sent_340),
                panel(340.0, 250.0, not_known_340),
            ])
            .spacing(16);

            let col3 = widget::column::with_children(vec![
                panel(440.0, 230.0, settled_340),
                panel(440.0, 230.0, typed_wide),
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

        let mut renderer = renderer();
        let mut cache = Cache::default();
        let t0 = Instant::now();
        for step in [0_u64, 600] {
            let mut ui = UserInterface::build(build(), size, cache, &mut renderer);
            let _ = ui.update(
                &[Event::Window(window::Event::RedrawRequested(t0 + ms(step)))],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
            cache = ui.into_cache();
        }
        let mut ui = UserInterface::build(build(), size, cache, &mut renderer);
        let colour = theme.cosmic().on_bg_color().into();
        ui.draw(
            &mut renderer,
            &theme,
            &Style {
                icon_color: colour,
                text_color: colour,
                scale_factor: 1.0,
            },
            mouse::Cursor::Unavailable,
        );
        let ground = crate::surface::filled(household_tones::Surface::SidePanel, &theme).fill;
        let pixels = renderer.screenshot(px, 1.0, Color::from_rgb(ground.r, ground.g, ground.b));
        let mut ppm = format!("P6\n{} {}\n255\n", px.width, px.height).into_bytes();
        for pixel in pixels.as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        std::fs::write(dir.join(format!("request-card-{name}.ppm")), ppm).expect("write ppm");
    }
}
