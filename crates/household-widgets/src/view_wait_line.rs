// SPDX-License-Identifier: GPL-3.0-only

//! The wait line: what a live wait from `household-wait` shows as it goes on
//! ([`WaitLine`]).
//!
//! It reads a [`WaitView`] and nothing else: nothing for the first 100 ms,
//! then a busy mark beside the label, then a bar (determinate or moving) with
//! its caption, and Cancel where the wait can be cancelled. Label and caption
//! stay on one ellipsized line (the whole text in the tip when cut) and a
//! cancellable wait reserves Cancel's room from the start, so nothing below
//! the line moves from its first moment to its last. Only a wait on a person
//! wraps, as its words do not change.

use super::label::is_cut;
use super::part::at_least;
use super::{
    ActionButton, IntoPart, Kind, Leaf, Level, Mistake, Part, TextStyle, TipText, Unmeasured,
    Value, Width, column, leaf, measures, own_root, row,
};
use crate::busy;
use crate::forward::untold;
use crate::reading::read;
use crate::spacing::{SPACE_XXS, SPACE_XXXS, control_height};
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use household_wait::{Tier, WaitView};

/// Whether a wait line may show Cancel, and the message it was given for it.
#[derive(Clone, Debug)]
enum Cancellation<Message> {
    /// The wait cannot be cancelled.
    NotAllowed,
    /// The wait can be cancelled; `None` until `.cancel(..)` is called, which
    /// is reported as [`Mistake::WaitWithNoCancel`].
    Allowed(Option<Message>),
}

/// What a wait shows as it runs: nothing at first, then a busy mark, then a
/// bar with its caption and Cancel where the wait can be cancelled.
///
/// It is made from a [`WaitView`] and nothing else, so an application cannot
/// draw a progress bar for work without a deadline, nor show a bar before the
/// wait's second is up. A failure past the deadline is a status notice,
/// not a wait line.
///
/// ```
/// use household_wait::{Kind, Spec, Waits};
/// use household_widgets::view::{Part, WaitLine};
///
/// #[derive(Clone)]
/// enum Message {
///     StopCheck,
/// }
///
/// fn checking<'a>(waits: &Waits, key: &household_wait::Key) -> Option<Part<'a, Message>> {
///     waits
///         .for_key(key)
///         .map(|wait| WaitLine::of(&wait).cancel(Message::StopCheck).into())
/// }
/// ```
///
/// There is no way to make one without a [`WaitView`]:
///
/// ```compile_fail,E0599
/// use household_widgets::view::WaitLine;
///
/// let line: WaitLine<()> = WaitLine::new("Checking");
/// ```
#[derive(Clone, Debug)]
pub struct WaitLine<Message> {
    shown: Tier,
    label: String,
    caption: Option<String>,
    fraction: Option<f32>,
    cancel: Cancellation<Message>,
}

impl<Message> WaitLine<Message> {
    /// The wait line for `wait`, showing whatever tier `household-wait` says
    /// is due now.
    pub fn of(wait: &WaitView<'_>) -> Self {
        Self {
            shown: wait.shown,
            label: wait.label.to_owned(),
            caption: wait.caption(),
            fraction: wait.fraction(),
            cancel: match wait.cancellable {
                true => Cancellation::Allowed(None),
                false => Cancellation::NotAllowed,
            },
        }
    }

    /// Sends `message` when Cancel is pressed. Cancel is shown only once the
    /// wait has reached its bar or is waiting on a person, and only if the
    /// wait can be cancelled; a cancellable wait without `.cancel(..)` is
    /// reported as [`Mistake::WaitWithNoCancel`] at every tier.
    pub fn cancel(mut self, message: Message) -> Self {
        if let Cancellation::Allowed(slot) = &mut self.cancel {
            *slot = Some(message);
        }
        self
    }

    /// The leaf that draws the wait itself, the cancellation state, and
    /// whether Cancel is visible at the current tier.
    fn parts(self) -> (Indicator, Cancellation<Message>, bool) {
        let show_cancel = matches!(self.shown, Tier::Bar | Tier::Person);
        let indicator = Indicator {
            shown: self.shown,
            label: self.label,
            caption: self.caption,
            fraction: Unmeasured(self.fraction),
        };
        (indicator, self.cancel, show_cancel)
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for WaitLine<Message> {
    fn into_part(self) -> Part<'a, Message> {
        let (indicator, cancel, show_cancel) = self.parts();
        let wait: Part<'a, Message> =
            at_least(measures::LABEL.pixels(), control_height(), leaf(indicator));
        match cancel {
            Cancellation::NotAllowed => wait,
            Cancellation::Allowed(None) => wait.mistaken(Some(Mistake::WaitWithNoCancel)),
            Cancellation::Allowed(Some(message)) => {
                // Keep Cancel's room from the start so nothing below jumps when
                // the wait promotes to a bar in narrow width.
                let cancel: Part<'a, Message> =
                    ActionButton::secondary("Cancel", message).unseen(!show_cancel);
                own_root(
                    [row(Kind::GroupRelated, [wait.clone(), cancel.clone()])],
                    column(Kind::RowList, [wait, cancel]),
                )
            }
        }
    }
}

impl<'a, Message: Clone + 'a> From<WaitLine<Message>> for Part<'a, Message> {
    fn from(line: WaitLine<Message>) -> Self {
        line.into_part()
    }
}

/// The wait itself, without its Cancel button: one leaf to the engine. The
/// fraction changes no size, so it is not hashed.
#[derive(Clone, Debug, Value)]
struct Indicator {
    shown: Tier,
    label: String,
    caption: Option<String>,
    fraction: Unmeasured<Option<f32>>,
}

impl Indicator {
    /// The words shown beside or above the bar
    fn words(&self) -> String {
        match &self.caption {
            Some(caption) if self.label.is_empty() => caption.clone(),
            Some(caption) => format!("{} · {caption}", self.label),
            None => self.label.clone(),
        }
    }
}

/// One line of `Interface` text that cuts with an ellipsis rather than wrapping.
fn one_line<'a, Message: 'a>(text: String) -> Element<'a, Message> {
    untold(read(
        TextStyle::Interface
            .text(text.clone())
            .wrapping(Wrapping::None)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1))),
        text,
    ))
}

impl<'a, Message: Clone + 'a> Leaf<'a, Message> for Indicator {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let content: Element<'a, Message> = match self.shown {
            Tier::Instant => widget::space().width(0).height(control_height()).into(),
            Tier::Spinner => {
                let mark = widget::container(busy::spinner(TextStyle::Interface))
                    .height(Length::Fixed(TextStyle::Interface.line()))
                    .align_y(Alignment::Center);
                widget::row::with_capacity(2)
                    .push(mark)
                    .push(one_line(self.label.clone()))
                    .spacing(SPACE_XXS)
                    .into()
            }
            Tier::Bar => {
                let bar = busy::bar(self.fraction.0)
                    .width(Length::Fill)
                    .girth(SPACE_XXXS);
                widget::column::with_capacity(2)
                    .push(one_line(self.words()))
                    .push(bar)
                    .spacing(SPACE_XXXS)
                    .width(Length::Fill)
                    .into()
            }
            // A wait on a person has unchanging words, so it wraps rather than
            // cutting.
            Tier::Person => untold(read(
                TextStyle::Interface.text(self.label.clone()),
                self.label.clone(),
            )),
        };
        Element::new(Announced {
            id: Id::unique(),
            content,
            said: Said {
                shown: self.shown,
                label: self.label.clone(),
                caption: self.caption.clone(),
                fraction: self.fraction.0,
            },
        })
    }

    fn tip(&self, _: Level, width: f32, said: Option<TipText>) -> Option<TipText> {
        let said_words = said.as_ref().and_then(TipText::words);
        match self.shown {
            Tier::Instant | Tier::Person => said,
            Tier::Spinner => {
                let needs = f32::from(TextStyle::Interface.letter_sized())
                    + SPACE_XXS
                    + TextStyle::Interface.width_of(&self.label);
                Some(TipText::lines([
                    is_cut(needs, width).then_some(self.label.as_str()),
                    said_words,
                ]))
            }
            Tier::Bar => {
                let words = self.words();
                let needs = TextStyle::Interface.width_of(&words);
                Some(TipText::lines([
                    is_cut(needs, width).then_some(words.as_str()),
                    said_words,
                ]))
            }
        }
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// What assistive technology is told of the wait
#[cfg_attr(
    not(feature = "a11y"),
    expect(dead_code, reason = "assistive technology alone is told it")
)]
struct Said {
    shown: Tier,
    label: String,
    caption: Option<String>,
    fraction: Option<f32>,
}

/// Announces `content` to assistive technology as a progress indicator (or a
/// polite live status while waiting on a person), forwarding every other hook
/// unchanged.
struct Announced<'a, Message> {
    id: Id,
    content: Element<'a, Message>,
    said: Said,
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Announced<'_, Message> {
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

    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Live, Node, Rect, Role};
        let role = match self.said.shown {
            Tier::Instant => return iced_accessibility::A11yTree::default(),
            Tier::Spinner | Tier::Bar => Role::ProgressIndicator,
            Tier::Person => Role::Status,
        };
        let bounds = layout.bounds();
        let mut node = Node::new(role);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_label(self.said.label.clone());
        if let Some(caption) = &self.said.caption {
            node.set_description(caption.clone());
        }
        if self.said.shown == Tier::Spinner {
            node.set_busy();
        }
        if self.said.shown == Tier::Person {
            node.set_live(Live::Polite);
        }
        if self.said.shown == Tier::Bar
            && let Some(fraction) = self.said.fraction
        {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(1.0);
            node.set_numeric_value(f64::from(fraction));
        }
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::{boxes_in, named};
    use super::super::{InterfaceSize, check, stages};
    use super::*;
    use crate::test_renderer::renderer;
    use crate::text_style::tests::WithInterfaceSize;
    use crate::window::fixture::Mounted;
    use cosmic::iced::Point;
    use household_wait::{Event as WaitEvent, Kind as WaitKind, Progress, Spec, Waits};
    use std::time::Instant;

    /// A wait at `tier`, with optional progress, stall and cancellation
    fn sample(
        tier: Tier,
        label: &str,
        progress: Option<Progress>,
        stalled: bool,
        cancellable: bool,
    ) -> (Waits, household_wait::WaitId) {
        let mut waits = Waits::default();
        let mut spec = Spec::new(
            match (tier, cancellable) {
                (Tier::Person, _) => WaitKind::Person,
                (Tier::Bar, true) => WaitKind::Long,
                _ => WaitKind::Local,
            },
            label,
        );
        if cancellable {
            spec = spec.cancellable();
        }
        let (id, _events) =
            waits.start(spec, |_ctx| async { Ok::<(), household_wait::Problem>(()) });
        if tier != Tier::Instant && tier != Tier::Person {
            waits.apply::<()>(WaitEvent::Promote(id, tier));
        }
        if let Some(progress) = progress {
            waits.apply::<()>(WaitEvent::Progress(id, progress));
        }
        if stalled {
            waits.apply::<()>(WaitEvent::Stalled(id));
        }
        (waits, id)
    }

    // Every tier's indicator may be kept by value, and changing the fraction
    // changes no size.
    #[test]
    fn the_wait_line_may_be_kept_by_value() {
        let renderer = renderer();
        let progress = |done| Progress {
            done,
            total: Some(100),
            detail: "Charts".into(),
        };
        for (tier, prog) in [
            (Tier::Instant, None),
            (Tier::Spinner, None),
            (Tier::Bar, None),
            (Tier::Bar, Some(progress(25))),
            (Tier::Bar, Some(progress(75))),
            (Tier::Person, None),
        ] {
            let (waits, id) = sample(tier, "Checking the harbour", prog, false, true);
            let wait = waits.get(id).expect("live wait");
            let (indicator, _, _) = WaitLine::<()>::of(&wait).cancel(()).parts();
            assert_eq!(check::<(), _>(&indicator, &renderer), [], "{tier:?}");
        }
        // Fraction is Unmeasured: two fractions measure identically
        let size = |done| {
            let (waits, id) = sample(
                Tier::Bar,
                "Checking the harbour",
                Some(progress(done)),
                false,
                false,
            );
            let wait = waits.get(id).expect("live wait");
            let part = WaitLine::<()>::of(&wait).named("wait");
            named(&boxes_in(&part, 400.0, 200.0), "wait").size()
        };
        assert_eq!(size(10), size(90));
    }

    // Nothing, the busy mark and the bar (short label, long file name, and
    // stalled) all have one height at every interface size, both wide and at
    // 240 px, so nothing below jumps from the wait's first moment to its last.
    #[test]
    fn one_height_for_nothing_mark_and_bar() {
        let long_file = Progress {
            done: 12,
            total: Some(300),
            detail: "harbour-soundings-2026-12-31-north-channel-survey-final.tar.gz".into(),
        };
        let cases: [(Tier, &str, Option<Progress>, bool); 5] = [
            (Tier::Instant, "Checking", None, false),
            (Tier::Spinner, "Checking the harbour", None, false),
            (Tier::Bar, "Checking the harbour", None, false),
            (Tier::Bar, "Checking the harbour", Some(long_file), false),
            (Tier::Bar, "Checking the harbour", None, true),
        ];
        for size in InterfaceSize::ALL {
            let _size = WithInterfaceSize::set(size);
            for (width, cancellable) in
                [(500.0, false), (500.0, true), (240.0, false), (240.0, true)]
            {
                let mut heights = Vec::new();
                for (tier, label, prog, stalled) in &cases {
                    let (waits, id) = sample(*tier, label, prog.clone(), *stalled, cancellable);
                    let wait = waits.get(id).expect("live wait");
                    let part = WaitLine::of(&wait).cancel(()).named("wait");
                    let view = stages(Vec::<Part<'_, ()>>::new(), part);
                    assert_eq!(
                        view.problems(&renderer(), Size::new(width, 200.0)),
                        [],
                        "{size:?} {width} {cancellable} {tier:?} stalled={stalled}"
                    );
                    let box_ = named(
                        &view.shown(&renderer(), Size::new(width, 200.0)).boxes(),
                        "wait",
                    );
                    heights.push((*tier, *stalled, box_.height));
                }
                let expected = if cancellable && width == 240.0 {
                    control_height() + SPACE_XXXS + control_height()
                } else {
                    control_height()
                };
                for (tier, stalled, height) in heights {
                    assert_eq!(
                        height, expected,
                        "{size:?} width={width} cancellable={cancellable} {tier:?} stalled={stalled}"
                    );
                }
            }
        }
    }

    // Cut spinner and bar words carry the full text in their tip.
    #[test]
    fn cut_wait_words_show_full_text_in_tip() {
        let long_file = Progress {
            done: 12,
            total: Some(300),
            detail: "harbour-soundings-2026-12-31-north-channel-survey-final.tar.gz".into(),
        };
        let (waits, id) = sample(Tier::Bar, "Scanning", Some(long_file), false, false);
        let wait = waits.get(id).expect("live wait");
        let (indicator, _, _) = WaitLine::<()>::of(&wait).parts();
        let narrow_tip = Leaf::<()>::tip(&indicator, Level::Preferred, 200.0, None);
        assert_eq!(
            narrow_tip.as_ref().and_then(TipText::words),
            Some(indicator.words().as_str())
        );
        let wide_tip = Leaf::<()>::tip(&indicator, Level::Preferred, 2000.0, None);
        assert_eq!(wide_tip.as_ref().and_then(TipText::words), None);
    }

    // Cancel is shown only when the wait is cancellable and past the spinner
    // tier, sends its message when pressed, and moves under the bar in a narrow
    // room. A cancellable wait given no `.cancel(..)` reports WaitWithNoCancel
    // at every tier.
    #[test]
    fn cancel_shows_when_allowed_and_missing_cancel_is_a_mistake() {
        let (waits, id) = sample(Tier::Bar, "Checking the harbour", None, false, true);
        let wait = waits.get(id).expect("live wait");
        let wide = WaitLine::of(&wait).cancel(1_u8).named("wait");
        let wide_box = named(&boxes_in(&wide, 400.0, 200.0), "wait");
        let narrow_box = named(&boxes_in(&wide, 240.0, 200.0), "wait");
        assert_eq!(wide_box.height, control_height());
        assert_eq!(
            narrow_box.height,
            control_height() + SPACE_XXXS + control_height()
        );

        // Pressing Cancel on a cancellable bar sends the message; pressing
        // where Cancel would be during Spinner (unseen) sends nothing.
        let view = move || {
            let (waits, id) = sample(Tier::Bar, "Checking the harbour", None, false, true);
            let wait = waits.get(id).expect("live wait");
            stages(
                Vec::<Part<'static, u8>>::new(),
                WaitLine::of(&wait).cancel(7).into_part(),
            )
            .into()
        };
        let mut window = Mounted::new(Size::new(400.0, 100.0));
        window.frame(&view, Instant::now());
        let sent = window.press(&view, Point::new(370.0, 16.0), mouse::Button::Left);
        assert_eq!(sent, [7]);

        let spinner_view = move || {
            let (waits, id) = sample(Tier::Spinner, "Checking the harbour", None, false, true);
            let wait = waits.get(id).expect("live wait");
            stages(
                Vec::<Part<'static, u8>>::new(),
                WaitLine::of(&wait).cancel(7).into_part(),
            )
            .into()
        };
        let mut window = Mounted::new(Size::new(400.0, 100.0));
        window.frame(&spinner_view, Instant::now());
        assert!(
            window
                .press(&spinner_view, Point::new(370.0, 16.0), mouse::Button::Left)
                .is_empty()
        );

        // A cancellable wait given no `.cancel(..)` is a Mistake at every tier
        for tier in [Tier::Instant, Tier::Spinner, Tier::Bar, Tier::Person] {
            let (waits, id) = sample(tier, "Checking the harbour", None, false, true);
            let wait = waits.get(id).expect("live wait");
            let view = stages(
                Vec::<Part<'_, ()>>::new(),
                WaitLine::<()>::of(&wait).named("wait"),
            );
            let mistakes: Vec<_> = view
                .problems(&renderer(), Size::new(400.0, 100.0))
                .into_iter()
                .map(|problem| problem.mistake)
                .collect();
            assert_eq!(mistakes, [Mistake::WaitWithNoCancel], "{tier:?}");
        }

        // A non-cancellable wait without `.cancel(..)` has no mistake
        let (waits, id) = sample(Tier::Bar, "Checking the harbour", None, false, false);
        let wait = waits.get(id).expect("live wait");
        let view = stages(
            Vec::<Part<'_, ()>>::new(),
            WaitLine::<()>::of(&wait).named("wait"),
        );
        assert_eq!(view.problems(&renderer(), Size::new(400.0, 100.0)), []);
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_is_given_a_progress_bar_with_its_value_and_words() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::{Live, Role};

        let nodes_of = |tier, prog| {
            let (waits, id) = sample(tier, "Checking the harbour", prog, false, true);
            let wait = waits.get(id).expect("live wait");
            let mut element: Element<'_, ()> = stages(
                Vec::<Part<'_, ()>>::new(),
                WaitLine::of(&wait).cancel(()).into_part(),
            )
            .into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            let told = element.as_widget().a11y_nodes(
                Layout::new(&node),
                &tree,
                mouse::Cursor::Unavailable,
            );
            told.root()
                .iter()
                .chain(told.children())
                .map(|node| node.node().clone())
                .collect::<Vec<_>>()
        };

        assert!(nodes_of(Tier::Instant, None).is_empty());

        let spinner = nodes_of(Tier::Spinner, None);
        assert_eq!(spinner.len(), 1);
        assert_eq!(spinner[0].role(), Role::ProgressIndicator);
        assert_eq!(spinner[0].label(), Some("Checking the harbour"));
        assert!(spinner[0].is_busy());
        assert_eq!(spinner[0].numeric_value(), None);

        let progress = Progress {
            done: 3,
            total: Some(10),
            detail: "Tide tables".into(),
        };
        let bar = nodes_of(Tier::Bar, Some(progress));
        let bar_node = bar
            .iter()
            .find(|node| node.role() == Role::ProgressIndicator)
            .expect("progress indicator");
        assert_eq!(bar_node.label(), Some("Checking the harbour"));
        assert_eq!(bar_node.description(), Some("3 of 10: Tide tables"));
        assert_eq!(bar_node.min_numeric_value(), Some(0.0));
        assert_eq!(bar_node.max_numeric_value(), Some(1.0));
        assert!((bar_node.numeric_value().expect("value") - 0.3).abs() < 1e-6);
        assert!(
            bar.iter()
                .any(|node| node.role() == Role::Button && node.label() == Some("Cancel"))
        );

        let person = nodes_of(Tier::Person, None);
        let status = person
            .iter()
            .find(|node| node.role() == Role::Status)
            .expect("person status");
        assert_eq!(status.label(), Some("Checking the harbour"));
        assert_eq!(status.live(), Some(Live::Polite));
    }
}
