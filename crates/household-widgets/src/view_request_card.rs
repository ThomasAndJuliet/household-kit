// SPDX-License-Identifier: GPL-3.0-only

//! The request card ([`RequestCard`]) and the persistent place that holds it
//! ([`RequestPlace`]).
//!
//! An agent (or the person's own action) asks for permission or an answer in
//! this card. Only [`RequestPlace`] is a [`Part`]: it stays mounted even when
//! empty so the guard ([`crate::answering::Guard`]) remembers what stood there
//! across brief gaps, resets all inner state whenever the request key changes,
//! catches keyboard focus on the frame (and remembers it across empty gaps)
//! without letting a second Enter fire the next request, and keeps who asks
//! and the answers in sight whatever the body or title length.
//!
//! # Known limits
//!
//! - The card needs the height of its answers and one line of each other part;
//!   where there is less, what holds it scrolls.
//! - A body holding a [`CommandBox`](super::CommandBox) among other parts gets
//!   a second scroller, because only a direct `CommandBox` body is recognized
//!   as having its own scroller.
//! - Pointer presses carry no event timestamp, so the clock is read when they
//!   are handled; if the window stalls for more than 200 ms just after a
//!   replacement, a press made during the stall counts.

use super::command_box::COMMAND_CAP_LINES;
use super::figures::MeaningLine;
use super::label::TextTone;
use super::part::{announced, at_least_height, decorated, line_top_aligned, padded};
use super::{
    ActionButton, Extent, Icon, IntoPart, Kind, Leaf, Level, Meaning, Mistake, Name, Notice, Part,
    TextStyle, Value, Width, column, leaf, own_root, row, scroller, wrap,
};
use crate::answering::{Decision, Frame, Guard};
use crate::busy;
use crate::focus::{FocusProbe, LeavesTheFocus, Wanted, leaves_the_focus};
use crate::forward::{InChild, untold};
use crate::scroll::scroll_by_key;
use crate::spacing::{SPACE_XXS, SPACE_XXXS, control_height};
use crate::surface;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Event, Length, Rectangle, Size, Vector, keyboard, touch, window};
use cosmic::{Element, Renderer, Theme, widget};
use std::any::Any;
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::marker::PhantomData;

/// Width of the warning contour drawn inside the card's edge.
const CARD_CONTOUR: f32 = 2.0;

/// Maximum height of the header or failure notice in the primary stage before
/// it scrolls inside itself, so untrusted text cannot push the answers out of
/// sight even inside an unbounded scrolling column (L7).
const HEADER_CAP_LINES: u16 = 4;

/// A request card being constructed: it has its identity, header, optional
/// body and optional waiting-behind count, and has **no state yet**.
///
/// Choose one of the four states — [`open`](Self::open), [`sent`](Self::sent),
/// [`not_known`](Self::not_known) or [`settled`](Self::settled) — and hand the
/// result to [`RequestPlace::new`]. A stateless card cannot be shown:
///
/// ```compile_fail,E0277
/// use household_widgets::view::{RequestCard, RequestPlace};
///
/// let card: RequestCard<'_, u32, ()> = RequestCard::new(1, "Builder", "2 min");
/// let _ = RequestPlace::new("ask", Some(card));
/// ```
///
/// Neither can a card be placed into a view without a [`RequestPlace`]:
///
/// ```compile_fail,E0277
/// use household_widgets::view::{Part, RequestCard};
///
/// let card = RequestCard::new(1_u32, "Builder", "2 min").sent("Allowed");
/// let _: Part<'_, ()> = card.into();
/// ```
///
/// A sent (or settled or not-known) card cannot be given answers or a problem:
///
/// ```compile_fail,E0599
/// use household_widgets::view::{ActionButton, RequestCard};
///
/// let card = RequestCard::new(1_u32, "Builder", "2 min")
///     .sent("Allowed")
///     .open([ActionButton::primary("Allow", ())], |_, _| ());
/// ```
///
/// An answer carries a reply value, not a message with another key:
///
/// ```compile_fail,E0308
/// use household_widgets::view::{ActionButton, RequestCard};
///
/// #[derive(Clone)]
/// enum Reply { Allow }
/// #[derive(Clone)]
/// enum Msg { Answered(u32, Reply) }
///
/// let _ = RequestCard::new(1_u32, "Builder", "2 min").open(
///     [ActionButton::primary("Allow", Msg::Answered(2, Reply::Allow))],
///     Msg::Answered,
/// );
/// ```
pub struct RequestCard<'a, Key, Message> {
    key: Key,
    title: Cow<'a, str>,
    subtitle: Option<Cow<'a, str>>,
    since: Cow<'a, str>,
    icon: Option<Icon>,
    body: Option<Part<'a, Message>>,
    waiting_behind: usize,
}

impl<'a, Key: Clone + Hash + Eq + 'a, Message: Clone + 'a> RequestCard<'a, Key, Message> {
    /// A request identified by `key`, showing `title` (who asks) and `since`
    /// (elapsed time, such as `"2 min"`). Changing `since` keeps the same
    /// identity and does not reset scroll, focus or pointer settling.
    pub fn new(key: Key, title: impl Into<Cow<'a, str>>, since: impl Into<Cow<'a, str>>) -> Self {
        Self {
            key,
            title: title.into(),
            subtitle: None,
            since: since.into(),
            icon: None,
            body: None,
            waiting_behind: 0,
        }
    }

    /// Secondary line under the title saying what is asked (such as
    /// `"asks to run"`). An empty string is omitted.
    pub fn subtitle(mut self, words: impl Into<Cow<'a, str>>) -> Self {
        let words = words.into();
        self.subtitle = (!words.is_empty()).then_some(words);
        self
    }

    /// Leading icon aligned with the first line of the title.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The request's body: a [`CommandBox`](super::CommandBox), a
    /// [`Field`](super::Field) for a typed answer, or any other part.
    pub fn body(mut self, body: impl IntoPart<'a, Message>) -> Self {
        self.body = Some(body.into_part());
        self
    }

    /// How many further requests wait behind this one (`0` hides the line).
    pub fn waiting_behind(mut self, count: usize) -> Self {
        self.waiting_behind = count;
        self
    }

    /// Open and waiting for an answer. Each [`ActionButton`] carries a `Reply`
    /// value, and the card binds its own `key` via `on_answer` so an answer
    /// cannot carry another request's key.
    pub fn open<Reply: Clone + 'a>(
        self,
        answers: impl IntoIterator<Item = ActionButton<Reply>>,
        on_answer: impl Fn(Key, Reply) -> Message + 'a,
    ) -> OpenRequest<'a, Key, Message> {
        let key = self.key.clone();
        let buttons = answers
            .into_iter()
            .map(|button| button.map(|reply| on_answer(key.clone(), reply)))
            .collect();
        OpenRequest {
            card: self,
            answers: buttons,
            problem: None,
        }
    }

    /// Answered and currently being delivered: shows `words` beside a busy
    /// mark in the answers row, keeping the same row height so nothing jumps.
    pub fn sent(self, words: impl Into<Cow<'a, str>>) -> ReadyRequest<'a, Key, Message> {
        ReadyRequest::of(self, CardState::Sent(words.into()))
    }

    /// Delivery of the answer could not be confirmed: shows `words` as a
    /// warning with an `"Ask again"` button that sends `again`.
    pub fn not_known(
        self,
        words: impl Into<Cow<'a, str>>,
        again: Message,
    ) -> ReadyRequest<'a, Key, Message> {
        ReadyRequest::of(
            self,
            CardState::NotKnown {
                words: words.into(),
                again,
            },
        )
    }

    /// Settled elsewhere while the person was looking at it: shows `words`
    /// with no actions to press.
    pub fn settled(self, words: impl Into<Cow<'a, str>>) -> ReadyRequest<'a, Key, Message> {
        ReadyRequest::of(self, CardState::Settled(words.into()))
    }
}

/// An open [`RequestCard`], accepting an optional [`problem`](Self::problem)
/// banner when sending an earlier answer failed (Q7).
///
/// Pass to [`RequestPlace::new`] directly or convert with `.into()` into
/// [`ReadyRequest`].
pub struct OpenRequest<'a, Key, Message> {
    card: RequestCard<'a, Key, Message>,
    answers: Vec<ActionButton<Message>>,
    problem: Option<Cow<'a, str>>,
}

impl<'a, Key, Message> OpenRequest<'a, Key, Message> {
    /// Shows an emphasised failure notice between the body and the answers
    /// when sending an answer failed, keeping the answers in place (Q7).
    pub fn problem(mut self, words: Option<impl Into<Cow<'a, str>>>) -> Self {
        self.problem = words.map(Into::into).filter(|w| !w.trim().is_empty());
        self
    }
}

impl<'a, Key: Hash, Message> From<OpenRequest<'a, Key, Message>>
    for ReadyRequest<'a, Key, Message>
{
    fn from(open: OpenRequest<'a, Key, Message>) -> Self {
        Self::of(
            open.card,
            CardState::Open {
                answers: open.answers,
                problem: open.problem,
            },
        )
    }
}

enum CardState<'a, Message> {
    Open {
        answers: Vec<ActionButton<Message>>,
        problem: Option<Cow<'a, str>>,
    },
    Sent(Cow<'a, str>),
    NotKnown {
        words: Cow<'a, str>,
        again: Message,
    },
    Settled(Cow<'a, str>),
}

/// A [`RequestCard`] whose state has been chosen, ready for
/// [`RequestPlace::new`]. Cannot be turned into a [`Part`] on its own.
pub struct ReadyRequest<'a, Key, Message> {
    key_hash: u64,
    title: Cow<'a, str>,
    subtitle: Option<Cow<'a, str>>,
    since: Cow<'a, str>,
    icon: Option<Icon>,
    body: Option<Part<'a, Message>>,
    waiting_behind: usize,
    state: CardState<'a, Message>,
    _key: PhantomData<Key>,
}

impl<'a, Key: Hash, Message> ReadyRequest<'a, Key, Message> {
    fn of(card: RequestCard<'a, Key, Message>, state: CardState<'a, Message>) -> Self {
        let mut hasher = DefaultHasher::new();
        card.key.hash(&mut hasher);
        Self {
            key_hash: hasher.finish(),
            title: card.title,
            subtitle: card.subtitle,
            since: card.since,
            icon: card.icon,
            body: card.body,
            waiting_behind: card.waiting_behind,
            state,
            _key: PhantomData,
        }
    }
}

impl<'a, Key, Message> ReadyRequest<'a, Key, Message> {
    fn contour(&self) -> Option<(Meaning, f32)> {
        match self.state {
            CardState::Open { .. } | CardState::Sent(_) | CardState::NotKnown { .. } => {
                Some((Meaning::Warning, CARD_CONTOUR))
            }
            CardState::Settled(_) => None,
        }
    }

    fn has_controls(&self) -> bool {
        match &self.state {
            CardState::Open { answers, .. } => !answers.is_empty(),
            CardState::NotKnown { .. } => true,
            CardState::Sent(_) | CardState::Settled(_) => false,
        }
    }

    fn a11y_label(&self) -> String {
        match &self.subtitle {
            Some(sub) => format!("{}, {sub}", self.title),
            None => self.title.to_string(),
        }
    }
}

/// The persistent place on screen that holds at most one request card.
///
/// Always mount the place even when there is no request (`None` or
/// [`RequestPlace::empty`]) so its guard remembers what stood there during
/// brief gaps (< 200 ms). Empty, it takes zero room and emits nothing to
/// assistive technology.
///
/// ```
/// use household_widgets::view::{ActionButton, CommandBox, Part, RequestCard, RequestPlace};
///
/// #[derive(Clone)]
/// enum Reply { Allow, Deny }
/// #[derive(Clone)]
/// enum Msg { Answered(u32, Reply) }
///
/// fn slot<'a>(command: Option<&'a str>) -> Part<'a, Msg> {
///     let card = command.map(|cmd| {
///         RequestCard::new(1_u32, "Builder", "2 min")
///             .subtitle("asks to run")
///             .body(CommandBox::new(cmd))
///             .open(
///                 [
///                     ActionButton::primary("Allow", Reply::Allow),
///                     ActionButton::secondary("Deny", Reply::Deny),
///                 ],
///                 Msg::Answered,
///             )
///     });
///     RequestPlace::new("ask", card).into()
/// }
/// ```
pub struct RequestPlace<'a, Key, Message> {
    name: Name,
    card: Option<ReadyRequest<'a, Key, Message>>,
    over: bool,
}

impl<'a, Key, Message> RequestPlace<'a, Key, Message> {
    /// A place with a stable `name` showing `card`, or empty when `None`.
    /// `name` stays the same for the place's whole life so its guard keeps
    /// what stood there across sibling changes and stage changes.
    pub fn new<C: Into<ReadyRequest<'a, Key, Message>>>(
        name: impl Into<Name>,
        card: Option<C>,
    ) -> Self {
        Self {
            name: name.into(),
            card: card.map(Into::into),
            over: false,
        }
    }

    /// An empty place with a stable `name` that stays mounted so a newly
    /// arriving request knows what stood here before.
    pub fn empty(name: impl Into<Name>) -> Self {
        Self {
            name: name.into(),
            card: None,
            over: false,
        }
    }

    /// Marks this place as laid over clickable content (such as a web page):
    /// a request appearing where nothing stood waits 200 ms, and a double
    /// click begun on the underlying content cannot answer the request.
    pub fn over_content(mut self) -> Self {
        self.over = true;
        self
    }
}

impl<'a, Key: 'a, Message: Clone + 'a> IntoPart<'a, Message> for RequestPlace<'a, Key, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let Self { name, card, over } = self;
        match card {
            None => {
                let inner: Part<'a, Message> = leaf(EmptyLeaf);
                decorated(Kind::GroupRelated, inner, move |content| {
                    Element::new(PlaceFrame {
                        content,
                        key: None,
                        contour: None,
                        has_controls: false,
                        over,
                        a11y_label: String::new(),
                    })
                })
                .named(name)
            }
            Some(card) => {
                let key = card.key_hash;
                let contour = card.contour();
                let has_controls = card.has_controls();
                let a11y_label = card.a11y_label();
                let inner = build_card_part(card).named(format!("req-{key:x}"));
                decorated(Kind::GroupRelated, inner, move |content| {
                    Element::new(PlaceFrame {
                        content,
                        key: Some(key),
                        contour,
                        has_controls,
                        over,
                        a11y_label: a11y_label.clone(),
                    })
                })
                .grows()
                .named(name)
            }
        }
    }
}

impl<'a, Key: 'a, Message: Clone + 'a> From<RequestPlace<'a, Key, Message>> for Part<'a, Message> {
    fn from(place: RequestPlace<'a, Key, Message>) -> Self {
        place.into_part()
    }
}

/// Builds the card layout:
///
/// - Header (1..4 lines), optional body (`CommandBox` or other body 1..11
///   lines), optional problem notice (1..4 lines), answers (at least
///   `control_height()` in all four states so nothing jumps) and optional
///   waiting-behind caption sit in one column with no nested scroller.
/// - Outer `CARD_CONTOUR` (2 px) padding wraps the inner 14 px padding so the
///   total inset stays `Kind::Dialog.inset()` (16 px) while no scrollbar
///   reaches onto the warning contour.
fn answer_identity(label: &str, occurrence: usize) -> (String, u64) {
    let part_name = if occurrence == 0 {
        format!("answer-{label}")
    } else {
        format!("answer-{label}-{occurrence}")
    };
    let mut hasher = DefaultHasher::new();
    (label, occurrence).hash(&mut hasher);
    (part_name, hasher.finish())
}

fn mark_answer<'a, Message: 'a>(part: Part<'a, Message>, answer_hash: u64) -> Part<'a, Message> {
    announced(part, move |content| {
        Element::new(AnswerBox {
            content,
            answer_hash,
        })
    })
}

fn polite_status<'a, Message: 'a>(
    key_hash: u64,
    kind: &'static str,
    said: String,
    part: Part<'a, Message>,
) -> Part<'a, Message> {
    announced(part, move |content| {
        Element::new(PoliteStatus {
            content,
            key_hash,
            kind,
            said: said.clone(),
        })
    })
}

fn build_card_part<'a, Key, Message: Clone + 'a>(
    card: ReadyRequest<'a, Key, Message>,
) -> Part<'a, Message> {
    let ReadyRequest {
        key_hash,
        title,
        subtitle,
        since,
        icon,
        body,
        waiting_behind,
        state,
        ..
    } = card;

    let icon_mistake = icon.as_ref().and_then(Icon::mistake);
    let header_capped = build_header_capped(icon, title, subtitle, since);

    let (problem_part, answers_part) = match state {
        CardState::Open { answers, problem } => {
            let problem_part = problem.map(|words| {
                let said = format!("{}: {words}", crate::meaning::name(Meaning::Failure));
                let notice: Part<'a, Message> =
                    Notice::new(Meaning::Failure, words).emphasised().into();
                polite_status(key_hash, "problem", said, notice.named("problem"))
            });
            let mut seen: HashMap<String, usize> = HashMap::new();
            let buttons: Vec<Part<'a, Message>> = answers
                .into_iter()
                .map(|button| {
                    let label = button.label().to_owned();
                    let occ = seen.entry(label.clone()).or_insert(0);
                    let (part_name, answer_hash) = answer_identity(&label, *occ);
                    *occ += 1;
                    mark_answer(button.named(part_name), answer_hash)
                })
                .collect();
            let answers_row =
                at_least_height(control_height(), wrap(Kind::GroupRelated, buttons).grows())
                    .named("answers");
            (problem_part, answers_row)
        }
        CardState::Sent(words) => {
            let said = words.to_string();
            let text = scroller(
                leaf(SentLine { words })
                    .shrinks_to(Extent::characters(8))
                    .grows(),
            )
            .down_to(Extent::lines(1))
            .up_to(Extent::lines(HEADER_CAP_LINES))
            .into_part()
            .grows();
            let row = at_least_height(
                control_height(),
                polite_status(key_hash, "sent", said, text),
            )
            .named("answers");
            (None, row)
        }
        CardState::NotKnown { words, again } => {
            let said = format!("{}: {words}", crate::meaning::name(Meaning::Warning));
            let warning: Part<'a, Message> = scroller(
                leaf(MeaningLine::wrapping(Meaning::Warning, words, TextStyle::Interface).tinted())
                    .shrinks_to(Extent::characters(8))
                    .grows(),
            )
            .down_to(Extent::lines(1))
            .up_to(Extent::lines(HEADER_CAP_LINES))
            .into_part()
            .grows();
            let warning = polite_status(key_hash, "not-known", said, warning);
            let (_, answer_hash) = answer_identity("Ask again", 0);
            let retry: Part<'a, Message> = mark_answer(
                ActionButton::secondary("Ask again", again).named("ask-again"),
                answer_hash,
            );
            let row = at_least_height(
                control_height(),
                own_root(
                    [row(Kind::GroupRelated, [warning.clone(), retry.clone()]).grows()],
                    column(Kind::RowList, [warning, retry]).grows(),
                )
                .grows(),
            )
            .named("answers");
            (None, row)
        }
        CardState::Settled(words) => {
            let said = words.to_string();
            let text = scroller(
                leaf(MutedText {
                    text: words,
                    style: TextStyle::Interface,
                })
                .shrinks_to(Extent::characters(8))
                .grows(),
            )
            .down_to(Extent::lines(1))
            .up_to(Extent::lines(HEADER_CAP_LINES))
            .into_part()
            .grows();
            let row = at_least_height(
                control_height(),
                polite_status(key_hash, "settled", said, text),
            )
            .named("answers");
            (None, row)
        }
    };

    let behind_part = (waiting_behind > 0).then(|| {
        let words = if waiting_behind == 1 {
            Cow::Borrowed("1 more request waits behind this one")
        } else {
            Cow::Owned(format!(
                "{waiting_behind} more requests wait behind this one"
            ))
        };
        leaf(MutedText {
            text: words,
            style: TextStyle::Caption,
        })
        .shrinks_to(Extent::characters(8))
        .grows()
        .named("behind")
    });

    let mut parts = vec![header_capped.named("header")];
    if let Some(body_part) = body {
        let bounded = if body_part.has_own_scroller() {
            body_part
        } else {
            scroller(body_part)
                .down_to(Extent::lines(1))
                .up_to(Extent::lines(COMMAND_CAP_LINES))
                .into_part()
                .grows()
        };
        parts.push(bounded.named("body"));
    }
    if let Some(problem) = problem_part {
        let bounded = scroller(problem)
            .down_to(Extent::lines(1))
            .up_to(Extent::lines(HEADER_CAP_LINES))
            .into_part()
            .grows();
        parts.push(bounded);
    }
    parts.push(answers_part);
    if let Some(behind) = behind_part {
        parts.push(behind);
    }

    let inset = Kind::Dialog.inset();
    let inner_inset = cosmic::iced::Padding {
        top: inset.top - CARD_CONTOUR,
        right: inset.right - CARD_CONTOUR,
        bottom: inset.bottom - CARD_CONTOUR,
        left: inset.left - CARD_CONTOUR,
    };
    padded(
        cosmic::iced::Padding::from(CARD_CONTOUR),
        padded(inner_inset, column(Kind::GroupRelated, parts).grows()).grows(),
    )
    .grows()
    .mistaken(icon_mistake)
}

fn build_header_capped<'a, Message: 'a>(
    icon: Option<Icon>,
    title: Cow<'a, str>,
    subtitle: Option<Cow<'a, str>>,
    since: Cow<'a, str>,
) -> Part<'a, Message> {
    let text = scroller(
        leaf(HeaderText { title, subtitle })
            .shrinks_to(Extent::characters(8))
            .grows(),
    )
    .down_to(Extent::lines(1))
    .up_to(Extent::lines(HEADER_CAP_LINES))
    .into_part()
    .grows();
    assemble_header_row(icon, text, since)
}

fn assemble_header_row<'a, Message: 'a>(
    icon: Option<Icon>,
    text: Part<'a, Message>,
    since: Cow<'a, str>,
) -> Part<'a, Message> {
    let mut items = Vec::with_capacity(3);
    if let Some(icon) = icon {
        items.push(leaf(HeaderIcon { icon }));
    }
    items.push(text);
    if !since.is_empty() {
        items.push(leaf(SinceText { since }));
    }
    line_top_aligned(Kind::DenseRow, items).grows()
}

// --- Value leaves for the card's pieces ----------------------------------------

/// Zero-size leaf shown when [`RequestPlace`] is empty.
#[derive(Clone, Copy, Debug, Value)]
struct EmptyLeaf;

impl<'a, Message: 'a> Leaf<'a, Message> for EmptyLeaf {
    fn view(&self, _: Level) -> Element<'a, Message> {
        untold(widget::space().width(0).height(0))
    }

    fn width(&self) -> Width {
        Width::Fixed
    }
}

/// Leading icon aligned to the first line of the card's title.
#[derive(Clone, Debug, Value)]
struct HeaderIcon {
    icon: Icon,
}

impl<'a, Message: 'a> Leaf<'a, Message> for HeaderIcon {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let size = TextStyle::Interface.line_sized();
        let picture = self.icon.draw_and_say(size, form);
        widget::container(picture)
            .height(Length::Fixed(TextStyle::InterfaceEmphasised.line()))
            .align_y(Alignment::Center)
            .into()
    }

    fn forms(&self) -> &'static [Level] {
        self.icon.forms()
    }

    fn mistakes(&self, _: &super::Beside) -> Vec<Mistake> {
        self.icon.mistake().into_iter().collect()
    }
}

/// Semibold title and optional muted caption subtitle.
#[derive(Clone, Debug, Value)]
struct HeaderText<'a> {
    title: Cow<'a, str>,
    subtitle: Option<Cow<'a, str>>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for HeaderText<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let title = TextStyle::InterfaceEmphasised.text(self.title.clone());
        match &self.subtitle {
            None => title.into(),
            Some(sub) => widget::column::with_capacity(2)
                .push(title)
                .push(
                    TextStyle::Caption
                        .text(sub.clone())
                        .class(TextTone::Muted.class()),
                )
                .spacing(SPACE_XXXS)
                .into(),
        }
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// Single-line muted timestamp aligned to the top-right of the header.
#[derive(Clone, Debug, Value)]
struct SinceText<'a> {
    since: Cow<'a, str>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for SinceText<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let text = TextStyle::Caption
            .text(self.since.clone())
            .wrapping(Wrapping::None)
            .class(TextTone::Muted.class());
        widget::container(text)
            .height(Length::Fixed(TextStyle::InterfaceEmphasised.line()))
            .align_y(Alignment::Center)
            .into()
    }

    fn width(&self) -> Width {
        Width::Fixed
    }
}

/// Busy mark beside words in the `sent` state.
#[derive(Clone, Debug, Value)]
struct SentLine<'a> {
    words: Cow<'a, str>,
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for SentLine<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let mark = widget::container(busy::spinner(TextStyle::Interface))
            .height(Length::Fixed(TextStyle::Interface.line()))
            .align_y(Alignment::Center);
        widget::row::with_capacity(2)
            .push(mark)
            .push(TextStyle::Interface.text(self.words.clone()))
            .spacing(SPACE_XXS)
            .into()
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// Muted wrapping text in `style` (for `settled` words and waiting-behind).
#[derive(Clone, Debug, Value)]
struct MutedText<'a> {
    text: Cow<'a, str>,
    style: TextStyle,
}

impl<'a, Message: 'a> Leaf<'a, Message> for MutedText<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        self.style
            .text(self.text.clone())
            .class(TextTone::Muted.class())
            .into()
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

// --- The persistent frame widget -----------------------------------------------

/// What a pointer press at a box in the place would act on: a specific answer
/// button on a request, or the rest of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Answer(u64, u64),
    Card(u64),
}

/// Marker handed to `Operation::custom` by [`AnswerBox`] so [`PlaceFrame`]
/// learns each answer button's current layout box without giving it an extra
/// widget id.
struct AnswerTag(u64);

/// Transparent wrapper round an answer button that reports its box to
/// [`AnswerBoxes`].
struct AnswerBox<'a, Message> {
    content: Element<'a, Message>,
    answer_hash: u64,
}

impl<Message> Widget<Message, Theme, Renderer> for AnswerBox<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        diff,
        size,
        layout,
        update,
        draw,
        mouse_interaction,
        overlay,
        drag_destinations,
        a11y_nodes
    );

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut tag = AnswerTag(self.answer_hash);
        operation.custom(None, layout.bounds(), &mut tag);
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, operation);
    }
}

/// Transparent wrapper that announces a state change (failure, sent,
/// not-known, settled) once, politely, with a stable accessibility id keyed by
/// `(request, kind)`, silencing any inner nodes.
struct PoliteStatus<'a, Message> {
    content: Element<'a, Message>,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    key_hash: u64,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    kind: &'static str,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    said: String,
}

impl<Message> Widget<Message, Theme, Renderer> for PoliteStatus<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        diff,
        size,
        layout,
        operate,
        update,
        draw,
        mouse_interaction,
        overlay,
        drag_destinations
    );

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Live, Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::Status);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_live(Live::Polite);
        node.set_label(self.said.clone());
        let mut told = self
            .content
            .as_widget()
            .a11y_nodes_in(layout, &tree.children, cursor);
        crate::forward::quiet_inside(&mut told);
        let id = Id::from(format!("request/{:x}/{}", self.key_hash, self.kind));
        A11yTree::node_with_child_tree(A11yNode::new(node, id), told)
    }
}

/// Silence every node inside the request group except explicit polite status
/// announcements (`PoliteStatus`).
#[cfg(feature = "a11y")]
fn quiet_non_status(tree: &mut iced_accessibility::A11yTree) {
    use iced_accessibility::accesskit::{Live, Role};
    let is_polite_status = |node: &iced_accessibility::accesskit::Node| {
        node.role() == Role::Status && node.live() == Some(Live::Polite)
    };
    for node in tree.root_mut() {
        if !is_polite_status(node.node()) {
            node.node_mut().set_live(Live::Off);
        }
    }
    for node in tree.children_mut() {
        if !is_polite_status(node.node()) {
            node.node_mut().set_live(Live::Off);
        }
    }
}

/// Collects the layout bounds of each answer button inside the card without
/// disturbing keyboard focus.
struct AnswerBoxes {
    key: u64,
    found: Vec<(Target, Rectangle)>,
}
leaves_the_focus!(AnswerBoxes);
impl LeavesTheFocus for AnswerBoxes {
    fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(AnswerTag(answer_hash)) = state.downcast_ref::<AnswerTag>() {
            self.found
                .push((Target::Answer(self.key, *answer_hash), bounds));
        }
    }
}

struct PlaceFrame<'a, Message> {
    content: Element<'a, Message>,
    key: Option<u64>,
    contour: Option<(Meaning, f32)>,
    has_controls: bool,
    over: bool,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    a11y_label: String,
}

impl<Message> PlaceFrame<'_, Message> {
    fn frame_of(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Frame<Target> {
        let scrolled = layout.virtual_offset();
        let Some(key) = self.key else {
            return Frame {
                boxes: Vec::new(),
                scrolled,
            };
        };
        let mut probe = AnswerBoxes {
            key,
            found: Vec::new(),
        };
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, &mut probe);
        probe.found.push((Target::Card(key), layout.bounds()));
        Frame {
            boxes: probe.found,
            scrolled,
        }
    }
}

struct PlaceState {
    guard: Guard<Target>,
    shown_key: Option<u64>,
    had_focus: bool,
    frame_focused: bool,
    frame_id: Id,
}

impl Default for PlaceState {
    fn default() -> Self {
        Self {
            guard: Guard::default(),
            shown_key: None,
            had_focus: false,
            frame_focused: false,
            frame_id: Id::unique(),
        }
    }
}

/// Focusable handle for the frame itself, exposed to operations only while the
/// frame holds focus (or when specifically targeted by id).
struct FrameFocus<'a>(&'a mut bool);

impl operation::Focusable for FrameFocus<'_> {
    fn is_focused(&self) -> bool {
        *self.0
    }

    fn focus(&mut self) {
        *self.0 = true;
    }

    fn unfocus(&mut self) {
        *self.0 = false;
    }
}

impl<Message> Widget<Message, Theme, Renderer> for PlaceFrame<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        size,
        layout,
        mouse_interaction,
        overlay,
        drag_destinations
    );

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PlaceState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PlaceState {
            shown_key: self.key,
            ..PlaceState::default()
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<PlaceState>();
        let pressable_focused = tree.children.iter().any(crate::pressable::any_has_focus);
        let was_focused = state.had_focus || state.frame_focused || pressable_focused;

        if state.shown_key != self.key {
            state.shown_key = self.key;
            state.had_focus = false;
            // Remember focus across empty gaps until a press or focus elsewhere.
            state.frame_focused = was_focused;
            // Reset the inner widget tree completely so held presses, scroll
            // offsets, caret state and focus cannot carry across requests.
            tree.children = vec![Tree::new(&self.content)];
        } else {
            crate::forward::diff_in(&mut tree.children, self.content.as_widget_mut());
            if was_focused && self.key.is_some() && !self.has_controls {
                let still_focused = tree.children.iter().any(crate::pressable::any_has_focus);
                if !still_focused {
                    state.had_focus = false;
                    state.frame_focused = true;
                }
            }
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_mut::<PlaceState>();
        let mut wanted = Wanted::default();
        operation.custom(None, layout.bounds(), &mut wanted);
        let expose_frame = state.frame_focused
            || (self.key.is_some() && wanted.0.as_ref() == Some(&state.frame_id));
        if expose_frame {
            let id = state.frame_id.clone();
            let mut focus = FrameFocus(&mut state.frame_focused);
            operation.focusable(Some(&id), layout.bounds(), &mut focus);
        }
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, operation);

        let mut probe = FocusProbe::default();
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, &mut probe);
        let state = tree.state.downcast_mut::<PlaceState>();
        state.had_focus = probe.focused_bounds().is_some();
        if state.had_focus {
            state.frame_focused = false;
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        match event {
            Event::Window(window::Event::RedrawRequested(at)) => {
                let at = crate::popup::redraw_time(*at);
                let frame = self.frame_of(tree, layout, renderer);
                let state = tree.state.downcast_mut::<PlaceState>();
                state.guard.drawn(frame, at);
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) if *button != mouse::Button::Left => {
                tree.state.downcast_mut::<PlaceState>().frame_focused = false;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let pos = if self.over {
                    cursor.position()
                } else {
                    cursor.position_over(layout.bounds())
                };
                let frame = self.frame_of(tree, layout, renderer);
                let state = tree.state.downcast_mut::<PlaceState>();
                state.frame_focused = false;
                if let Some(pos) = pos {
                    let decision = state.guard.press(
                        &frame,
                        pos - frame.scrolled,
                        crate::popup::now(),
                        self.over,
                    );
                    if decision == Decision::Refuse {
                        shell.capture_event();
                        return;
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter))
                    || matches!(key, keyboard::Key::Character(c) if c.as_str() == " ") =>
            {
                let state = tree.state.downcast_mut::<PlaceState>();
                if self.key.is_some()
                    && state.frame_focused
                    && !modifiers.control()
                    && !modifiers.alt()
                    && !modifiers.logo()
                {
                    shell.capture_event();
                    return;
                }
            }
            _ => {}
        }

        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let focus_here = {
            let state = tree.state.downcast_ref::<PlaceState>();
            state.had_focus || state.frame_focused
        };
        if self.key.is_some() && focus_here {
            scroll_by_key(
                self.content.as_widget_mut(),
                &mut tree.children,
                layout,
                renderer,
                event,
                shell,
            );
        }

        let mut probe = FocusProbe::default();
        self.content
            .as_widget_mut()
            .operate_in(&mut tree.children, layout, renderer, &mut probe);
        let state = tree.state.downcast_mut::<PlaceState>();
        state.had_focus = probe.focused_bounds().is_some();
        if state.had_focus {
            state.frame_focused = false;
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.key.is_none() {
            return;
        }
        let paint = surface::contoured(household_tones::Surface::Popup, self.contour, theme);
        surface::draw(renderer, &paint, layout.bounds(), None, &[]);
        let inner = paint.handed_on(style);
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            &inner,
            layout,
            cursor,
            viewport,
        );
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Live, Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let Some(key) = self.key else {
            return A11yTree::default();
        };
        let bounds = layout.bounds();
        let mut node = Node::new(Role::Group);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_label(self.a11y_label.clone());
        node.set_live(Live::Polite);
        let mut told = self
            .content
            .as_widget()
            .a11y_nodes_in(layout, &tree.children, cursor);
        quiet_non_status(&mut told);
        let id = Id::from(format!("request/{key:x}"));
        A11yTree::node_with_child_tree(A11yNode::new(node, id), told)
    }
}

#[cfg(test)]
#[path = "view_request_card_tests.rs"]
mod tests;
