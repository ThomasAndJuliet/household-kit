// SPDX-License-Identifier: GPL-3.0-only

//! A plan's steps ([`PlanSteps`]): bars that narrow with the room and open into
//! the full step list (section 7.4 of the widgets design).
//!
//! - **Closed**: one rounded bar per step (done in ink, under way in accent,
//!   to do in the neutral track) with a disclosure chevron at the end, and the
//!   step under way beneath in Caption style (whose line stays reserved even
//!   when no step is under way so nothing below moves).
//! - **Open**: the same bars and chevron in the same place, with every step
//!   below each with its sign (green checkmark, accent dot with semibold
//!   words, or muted dot with regular words).
//! - **Empty**: a plan with no steps draws nothing.
//! - **Less room**: the bars narrow down to `SPACE_XXS` (8 px) each, then
//!   `"{done} of {total}"` stands in their place.
//! - **Assistive technology**: a disclosure button announcing expanded state,
//!   and when open a `Role::List` with one `Role::ListItem` per step naming
//!   its state in words.

use super::icon::UntoldIcon;
use super::label::{Lines, TextTone};
use super::part::{announced, line, stacked};
use super::pressed::{Pressed, pressed};
use super::{
    Extent, Icon, IntoPart, Kind, Leaf, Level, Meaning, Part, Reason, TextStyle, Value, Width,
    chevron, leaf, own_root,
};
use crate::forward::{told_list, told_list_item, untold};
use crate::meaning;
use crate::menu_parts::{RowContour, row_paint};
use crate::pressable::{Standing, State};
use crate::reading::read;
use crate::spacing::{SPACE_XXS, SPACE_XXXS};
use cosmic::iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer, svg};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Border, Color, ContentFit, Length, Rectangle, Size};
use cosmic::{Element, Renderer, Theme, widget};
use std::borrow::Cow;
use std::sync::LazyLock;

/// The state of one step in a [`PlanSteps`] list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepState {
    /// Finished: dark-ink bar, green checkmark in the open list.
    Done,
    /// Currently running: accent bar, accent dot and semibold words.
    UnderWay,
    /// Not started yet: faint track bar, muted dot and regular words.
    Pending,
}

impl StepState {
    /// Plain-English name of this state for assistive technology.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::UnderWay => "Under way",
            Self::Pending => "To do",
        }
    }
}

/// One step in a [`PlanSteps`] list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PlanStep<'a> {
    words: Cow<'a, str>,
    state: StepState,
}

impl<'a> PlanStep<'a> {
    /// A step with `words` in `state`.
    pub fn new(words: impl Into<Cow<'a, str>>, state: StepState) -> Self {
        Self {
            words: words.into(),
            state,
        }
    }

    /// A completed step.
    pub fn done(words: impl Into<Cow<'a, str>>) -> Self {
        Self::new(words, StepState::Done)
    }

    /// The step currently under way.
    pub fn under_way(words: impl Into<Cow<'a, str>>) -> Self {
        Self::new(words, StepState::UnderWay)
    }

    /// A step not started yet.
    pub fn pending(words: impl Into<Cow<'a, str>>) -> Self {
        Self::new(words, StepState::Pending)
    }

    /// The step's words.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// The step's current state.
    pub const fn state(&self) -> StepState {
        self.state
    }
}

/// Progress through a plan's steps: closed as bars and the step under way,
/// open as all steps each with its sign, toggling via `message`.
///
/// An empty slice draws nothing.
///
/// ```
/// use household_widgets::view::{Part, PlanStep, PlanSteps};
///
/// #[derive(Clone)]
/// enum Message {
///     TogglePlan,
/// }
///
/// fn plan<'a>(steps: &'a [PlanStep<'a>], open: bool) -> Part<'a, Message> {
///     PlanSteps::new(steps, open, Message::TogglePlan).into()
/// }
/// ```
#[derive(Clone, Debug)]
pub struct PlanSteps<'a, Message> {
    steps: &'a [PlanStep<'a>],
    open: bool,
    message: Message,
    reason: Reason,
}

impl<'a, Message> PlanSteps<'a, Message> {
    /// A plan-steps block for `steps`, currently `open`, sending `message`
    /// when toggled. An empty slice draws nothing.
    pub fn new(steps: &'a [PlanStep<'a>], open: bool, message: Message) -> Self {
        Self {
            steps,
            open,
            message,
            reason: Reason::default(),
        }
    }

    /// The disclosure cannot be toggled now, for `reason`, which its tooltip
    /// says.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    fn summary(&self) -> String {
        let done = self
            .steps
            .iter()
            .filter(|step| step.state == StepState::Done)
            .count();
        format!("{done} of {}", self.steps.len())
    }

    fn current_words(&self) -> Option<&'a str> {
        self.steps
            .iter()
            .find(|step| step.state == StepState::UnderWay)
            .map(|step| step.words.as_ref())
    }
}

/// Least legible width of one step bar before the bar row gives way to
/// `"{done} of {total}"` alone.
const BAR_MIN: f32 = SPACE_XXS;

/// Minimum width required by `count` step bars separated by `SPACE_XXXS`.
fn bars_min_width(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let count_f = count as f32;
    count_f * BAR_MIN + (count - 1) as f32 * SPACE_XXXS
}

/// Symbolic checkmark SVG for completed plan steps. Kept inline rather than
/// using `Icon::meaning(Meaning::Success)` because `emblem-ok-symbolic` is
/// looked up by name from `XDG_DATA_DIRS` icon themes and draws blank when no
/// icon theme is installed (e.g. under `ICONS=none`).
static CHECK_SVG: LazyLock<svg::Handle> = LazyLock::new(|| {
    svg::Handle::from_memory(
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="M3 8.5 L6.5 12 L13 4.5" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
            .as_slice(),
    )
});

/// Row of equal-width rounded bars representing each step's state.
#[derive(Clone, Debug, Value)]
struct BarsLeaf {
    states: Vec<StepState>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for BarsLeaf {
    fn view(&self, _: Level) -> Element<'a, Message> {
        Element::new(BarsWidget {
            states: self.states.clone(),
        })
    }

    fn width(&self) -> Width {
        // Preferred and minimum width are reported by BarsWidget's layout;
        // grow to fill available width and shrink down to BAR_MIN per bar.
        Width::Fixed
    }
}

struct BarsWidget {
    states: Vec<StepState>,
}

impl<Message> Widget<Message, Theme, Renderer> for BarsWidget {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(SPACE_XXS))
    }

    fn layout(
        &mut self,
        _: &mut cosmic::iced::advanced::widget::Tree,
        _: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let min_w = bars_min_width(self.states.len());
        let width = if limits.max().width.is_finite() {
            limits.max().width.max(min_w)
        } else {
            // Preferred width: room for ~36 px per bar as in the drawing.
            let count = self.states.len();
            if count == 0 {
                0.0
            } else {
                count as f32 * 36.0 + (count - 1) as f32 * SPACE_XXXS
            }
        };
        layout::Node::new(limits.resolve(
            Length::Fill,
            Length::Fixed(SPACE_XXS),
            Size::new(width, SPACE_XXS),
        ))
    }

    fn draw(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let count = self.states.len();
        if count == 0 {
            return;
        }
        let bounds = layout.bounds();
        let gaps = (count - 1) as f32 * SPACE_XXXS;
        let bar_width = ((bounds.width - gaps) / count as f32).max(0.0);
        if bar_width <= 0.0 {
            return;
        }
        let done_colour = style.text_color;
        let active_colour: Color = theme.cosmic().accent_text_color().into();
        let pending_colour = meaning::track_colour(theme);
        let radius = [SPACE_XXXS.min(bar_width / 2.0); 4].into();

        for (i, state) in self.states.iter().enumerate() {
            let x = bounds.x + i as f32 * (bar_width + SPACE_XXXS);
            let colour = match state {
                StepState::Done => done_colour,
                StepState::UnderWay => active_colour,
                StepState::Pending => pending_colour,
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x,
                        y: bounds.y,
                        width: bar_width,
                        height: bounds.height,
                    },
                    border: Border {
                        radius,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                colour,
            );
        }
    }
}

/// Compact summary count (`"3 of 12"`) shown when width is too narrow for bars.
#[derive(Clone, Debug, Value)]
struct SummaryLeaf(String);

impl<'a, Message: 'a> Leaf<'a, Message> for SummaryLeaf {
    fn view(&self, _: Level) -> Element<'a, Message> {
        untold(read(
            TextStyle::Caption
                .text(self.0.clone())
                .wrapping(Wrapping::None)
                .class(TextTone::Muted.class()),
            self.0.clone(),
        ))
    }
}

/// Circular 8 px dot for `UnderWay` (accent) and `Pending` (muted track) steps.
struct StepDot {
    active: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for StepDot {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(SPACE_XXS), Length::Fixed(SPACE_XXS))
    }

    fn layout(
        &mut self,
        _: &mut cosmic::iced::advanced::widget::Tree,
        _: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(
            Length::Fixed(SPACE_XXS),
            Length::Fixed(SPACE_XXS),
            Size::new(SPACE_XXS, SPACE_XXS),
        ))
    }

    fn draw(
        &self,
        _: &cosmic::iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let colour = if self.active {
            theme.cosmic().accent_text_color().into()
        } else {
            meaning::track_colour(theme)
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: layout.bounds(),
                border: Border {
                    radius: [SPACE_XXS / 2.0; 4].into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            colour,
        );
    }
}

/// One step row inside the open plan list: its state sign beside its wrapping
/// words, exposed to assistive technology as a `Role::ListItem` with its state
/// in words.
#[derive(Clone, Debug, Value)]
struct StepRowLeaf<'a> {
    state: StepState,
    words: Cow<'a, str>,
    position: usize,
}

impl<'a, Message: 'a> Leaf<'a, Message> for StepRowLeaf<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let sign_width = f32::from(TextStyle::Interface.letter_sized());
        let line_height = TextStyle::Interface.line();
        let sign_inner: Element<'a, Message> = match self.state {
            StepState::Done => meaning::tinted(
                Meaning::Success,
                crate::surface::Ground::here(),
                untold(
                    widget::svg::Svg::<Theme>::new(CHECK_SVG.clone())
                        .width(Length::Fixed(sign_width))
                        .height(Length::Fixed(sign_width))
                        .content_fit(ContentFit::Fill)
                        .symbolic(true),
                ),
            ),
            StepState::UnderWay => Element::new(StepDot { active: true }),
            StepState::Pending => Element::new(StepDot { active: false }),
        };
        let sign = widget::container(sign_inner)
            .width(Length::Fixed(sign_width))
            .height(Length::Fixed(line_height))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center);

        let text_style = match self.state {
            StepState::UnderWay => TextStyle::InterfaceEmphasised,
            StepState::Done | StepState::Pending => TextStyle::Interface,
        };
        let text = untold(read(
            text_style.text(self.words.clone()),
            self.words.clone(),
        ));
        let row = widget::row::with_capacity(2)
            .push(sign)
            .push(text)
            .spacing(SPACE_XXS)
            .align_y(Alignment::Start);

        let label = format!("{}: {}", self.state.name(), self.words);
        told_list_item(self.position, label, row)
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for PlanSteps<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        if self.steps.is_empty() {
            return stacked(SPACE_XXXS, Vec::<Part<'a, Message>>::new());
        }

        let summary = self.summary();
        let current = self.current_words();
        let a11y_label = match current {
            Some(words) if !self.open => format!("Plan, {summary}, {words}"),
            _ => format!("Plan, {summary}"),
        };
        let look = |state: State, theme: &Theme| {
            row_paint(false, false, RowContour::Rounded, state, theme)
        };
        let make_press = |content: Part<'a, Message>| {
            let press = Pressed::new(a11y_label.clone(), self.message.clone(), look)
                .standing(Standing::Opens(self.open))
                .disabled(self.reason.clone());
            pressed(content, Kind::DenseRow, press)
        };

        let chevron_part: Part<'a, Message> = leaf(UntoldIcon(Icon::silent(chevron(self.open))));
        let states: Vec<StepState> = self.steps.iter().map(|s| s.state).collect();
        let min_bars = bars_min_width(states.len());
        let bars_child: crate::layout::Child<'a, Message> = leaf(BarsLeaf { states }).into();
        let bars_part =
            super::part::unconverted(bars_child.weight(1.0).shrinks_to(move |_, _| min_bars))
                .grows();
        let wide_toggle =
            make_press(line(Kind::DenseRow, [bars_part, chevron_part.clone()]).grows());
        let narrow_toggle = make_press(
            line(
                Kind::DenseRow,
                [leaf(SummaryLeaf(summary)).grows(), chevron_part],
            )
            .grows(),
        );
        let toggle = own_root([wide_toggle], narrow_toggle);

        let side_inset = cosmic::iced::Padding::from([0.0, SPACE_XXS]);
        let below: Part<'a, Message> = if self.open {
            let total = self.steps.len();
            let step_parts = self.steps.iter().enumerate().map(|(position, step)| {
                leaf(StepRowLeaf {
                    state: step.state,
                    words: step.words.clone(),
                    position,
                })
            });
            let indented = super::part::unconverted(crate::layout::inset_child(
                stacked(SPACE_XXS, step_parts).grows().into(),
                side_inset,
                None,
                None,
            ))
            .grows();
            announced(indented, move |content| told_list(total, content))
        } else {
            let caption: Part<'a, Message> = Lines::new(current.unwrap_or(""), TextStyle::Caption)
                .tone(TextTone::Muted)
                .untold()
                .shrinks_to(Extent::characters(1))
                .grows();
            super::part::unconverted(crate::layout::inset_child(
                caption.into(),
                side_inset,
                None,
                None,
            ))
            .grows()
        };

        stacked(SPACE_XXXS, [toggle, below]).grows()
    }
}

impl<'a, Message: Clone + 'a> From<PlanSteps<'a, Message>> for Part<'a, Message> {
    fn from(plan: PlanSteps<'a, Message>) -> Self {
        plan.into_part()
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::named;
    use super::super::{check, stages};
    use super::*;
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::Point;
    use std::time::Instant;

    fn sample_steps() -> Vec<PlanStep<'static>> {
        vec![
            PlanStep::done("List the six row builders"),
            PlanStep::done("Agree the shared row's parts"),
            PlanStep::under_way("Write the row's stage list"),
            PlanStep::pending("Draw the row at 256, 340 and 480"),
            PlanStep::pending("Move the lists to the row"),
            PlanStep::pending("Compare with today's pictures"),
            PlanStep::pending("Remove the six builders"),
        ]
    }

    #[test]
    fn the_plan_steps_leaves_may_be_kept_by_value() {
        let renderer = renderer();
        let bars = BarsLeaf {
            states: vec![StepState::Done, StepState::UnderWay, StepState::Pending],
        };
        assert_eq!(check::<(), _>(&bars, &renderer), []);
        assert_eq!(
            check::<(), _>(&UntoldIcon(Icon::silent(chevron(false))), &renderer),
            []
        );
        assert_eq!(
            check::<(), _>(&UntoldIcon(Icon::silent(chevron(true))), &renderer),
            []
        );
        assert_eq!(
            check::<(), _>(&SummaryLeaf("3 of 12".into()), &renderer),
            []
        );
        for (i, state) in [StepState::Done, StepState::UnderWay, StepState::Pending]
            .into_iter()
            .enumerate()
        {
            let row = StepRowLeaf {
                state,
                words: Cow::Borrowed("Write the row's stage list"),
                position: i,
            };
            assert_eq!(check::<(), _>(&row, &renderer), [], "{state:?}");
        }
    }

    // With plenty of room the bars show (accent pixels in the toggle row); with
    // 12 steps in a narrow column where the bars cannot fit at 8 px each,
    // "3 of 12" stands in their place (no accent bar pixels). Opening grows
    // vertically to show all steps.
    #[test]
    fn bars_narrow_then_summary_stands_alone_and_opening_shows_steps() {
        static TWELVE: LazyLock<Vec<PlanStep<'static>>> = LazyLock::new(|| {
            (0..12)
                .map(|i| {
                    let state = if i < 3 {
                        StepState::Done
                    } else if i == 3 {
                        StepState::UnderWay
                    } else {
                        StepState::Pending
                    };
                    PlanStep::new(format!("Step {}", i + 1), state)
                })
                .collect()
        });

        let renderer = renderer();
        let closed_view = stages(
            Vec::<Part<'_, ()>>::new(),
            PlanSteps::new(&TWELVE, false, ()).named("plan"),
        );
        assert_eq!(closed_view.problems(&renderer, Size::new(316.0, 200.0)), []);
        assert_eq!(closed_view.problems(&renderer, Size::new(120.0, 200.0)), []);

        let has_accent_pixels = |width: f32| {
            let room = Size::new(width, 60.0);
            let view = || -> Element<'static, ()> {
                stages(
                    Vec::<Part<'static, ()>>::new(),
                    PlanSteps::new(&TWELVE, false, ()).into_part(),
                )
                .into()
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            let rgba = window.drawn(&view);
            let w = width as usize;
            // Inspect only the toggle row (top 32 px): accent bar has clear chroma,
            // while "3 of 12" + chevron are neutral greyscale.
            (0..32).any(|y| {
                (0..w).any(|x| {
                    let at = (y * w + x) * 4;
                    let max = rgba[at].max(rgba[at + 1]).max(rgba[at + 2]);
                    let min = rgba[at].min(rgba[at + 1]).min(rgba[at + 2]);
                    max - min > 30
                })
            })
        };
        assert!(has_accent_pixels(316.0), "wide plan should draw bars");
        assert!(
            !has_accent_pixels(120.0),
            "narrow 12-step plan should fall back to summary count"
        );

        // Open plan is taller than closed plan because every step is listed.
        let steps = sample_steps();
        let closed = stages(
            Vec::<Part<'_, ()>>::new(),
            PlanSteps::new(&steps, false, ()).named("plan"),
        );
        let open = stages(
            Vec::<Part<'_, ()>>::new(),
            PlanSteps::new(&steps, true, ()).named("plan"),
        );
        assert_eq!(open.problems(&renderer, Size::new(316.0, 400.0)), []);
        let closed_h = named(
            &closed.shown(&renderer, Size::new(316.0, 400.0)).boxes(),
            "plan",
        )
        .height;
        let open_h = named(
            &open.shown(&renderer, Size::new(316.0, 400.0)).boxes(),
            "plan",
        )
        .height;
        assert!(
            open_h > closed_h + 100.0,
            "closed={closed_h}, open={open_h}"
        );
    }

    // Space opens a plan and Space again folds it, keeping keyboard focus and
    // keeping the toggle button (and bars) at the exact same place.
    #[test]
    fn space_opens_a_plan_and_space_again_folds_it() {
        use cosmic::iced::Event;
        use cosmic::iced::keyboard::{self, Key};
        use std::cell::Cell;

        let open = Cell::new(false);
        let view = || -> Element<'static, u8> {
            stages(
                Vec::<Part<'static, u8>>::new(),
                PlanSteps::new(STATIC_STEPS, open.get(), 7_u8).into_part(),
            )
            .into()
        };
        let space = || {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character(" ".into()),
                modified_key: Key::Character(" ".into()),
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: Some(" ".into()),
                repeat: false,
            })
        };

        let mut window = Mounted::new(Size::new(316.0, 240.0));
        window.frame(&view, Instant::now());
        assert!(window.tab(&view, false).is_some());
        let mut before = crate::focus::FocusProbe::default();
        window.operate(&view, &mut before);
        let closed_bounds = before.focused_bounds().expect("focused closed toggle");

        // First Space opens the plan.
        assert_eq!(window.send(&view, &[space()]), [7]);
        open.set(true);
        window.frame(&view, Instant::now());
        let mut while_open = crate::focus::FocusProbe::default();
        window.operate(&view, &mut while_open);
        let open_bounds = while_open
            .focused_bounds()
            .expect("toggle must stay focused after opening");
        assert_eq!(
            open_bounds, closed_bounds,
            "toggle and bars must not move when opening"
        );

        // Second Space folds the plan again without re-tabbing.
        assert_eq!(window.send(&view, &[space()]), [7]);
        open.set(false);
        window.frame(&view, Instant::now());
        let mut after_fold = crate::focus::FocusProbe::default();
        window.operate(&view, &mut after_fold);
        assert_eq!(
            after_fold.focused_bounds(),
            Some(closed_bounds),
            "toggle must stay focused and unmoved after folding"
        );
    }

    // Closed height stays the same as a plan moves on, including when no step
    // is under way (all pending or all done), across all three interface sizes.
    // An empty plan draws nothing.
    #[test]
    fn closed_height_stays_the_same_as_a_plan_moves_on() {
        let all_pending = vec![PlanStep::pending("First"), PlanStep::pending("Second")];
        let first_under_way = vec![PlanStep::under_way("First"), PlanStep::pending("Second")];
        let second_under_way = vec![PlanStep::done("First"), PlanStep::under_way("Second")];
        let all_done = vec![PlanStep::done("First"), PlanStep::done("Second")];

        let renderer = renderer();
        for size in super::super::InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let heights: Vec<f32> = [&all_pending, &first_under_way, &second_under_way, &all_done]
                .into_iter()
                .map(|steps| {
                    let view = stages(
                        Vec::<Part<'_, ()>>::new(),
                        PlanSteps::new(steps, false, ()).named("plan"),
                    );
                    assert_eq!(view.problems(&renderer, Size::new(316.0, 200.0)), []);
                    named(
                        &view.shown(&renderer, Size::new(316.0, 200.0)).boxes(),
                        "plan",
                    )
                    .height
                })
                .collect();
            assert!(
                heights.windows(2).all(|pair| pair[0] == pair[1]),
                "closed height jumped at {size:?}: {heights:?}"
            );
        }

        // Empty plan draws nothing (hidden, no box, no problems).
        for open in [false, true] {
            let empty_view = stages(
                Vec::<Part<'_, ()>>::new(),
                PlanSteps::new(&[], open, ()).named("empty"),
            );
            assert_eq!(empty_view.problems(&renderer, Size::new(316.0, 200.0)), []);
            assert!(
                empty_view
                    .shown(&renderer, Size::new(316.0, 200.0))
                    .boxes()
                    .is_empty(),
                "empty plan must draw nothing (open={open})"
            );
        }
    }

    // Pressing the closed or open plan sends its toggle message.
    #[test]
    fn pressing_toggles_plan_steps() {
        let steps = sample_steps();
        let view = move || -> Element<'static, u8> {
            let steps: Vec<PlanStep<'static>> = steps.clone();
            // Leak-free static slice via static helper for mounted closure.
            let _ = steps;
            stages(
                Vec::<Part<'static, u8>>::new(),
                PlanSteps::new(STATIC_STEPS, false, 7_u8).into_part(),
            )
            .into()
        };
        let mut window = Mounted::new(Size::new(316.0, 120.0));
        window.frame(&view, Instant::now());
        let sent = window.press(&view, Point::new(80.0, 16.0), mouse::Button::Left);
        assert_eq!(sent, [7]);
    }

    const STATIC_STEPS: &[PlanStep<'static>] = &[
        PlanStep {
            words: Cow::Borrowed("List the six row builders"),
            state: StepState::Done,
        },
        PlanStep {
            words: Cow::Borrowed("Write the row's stage list"),
            state: StepState::UnderWay,
        },
        PlanStep {
            words: Cow::Borrowed("Remove the six builders"),
            state: StepState::Pending,
        },
    ];

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_hears_list_and_each_steps_state_in_words() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::Role;

        let inspect = |open: bool| {
            let mut element: Element<'_, u8> = stages(
                Vec::<Part<'_, u8>>::new(),
                PlanSteps::new(STATIC_STEPS, open, 1_u8).into_part(),
            )
            .into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(316.0, 300.0));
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
                .map(|n| n.node().clone())
                .collect::<Vec<_>>()
        };

        let closed_nodes = inspect(false);
        let closed_btn = closed_nodes
            .iter()
            .find(|n| n.role() == Role::Button)
            .expect("toggle button");
        assert_eq!(closed_btn.is_expanded(), Some(false));

        let open_nodes = inspect(true);
        let open_btn = open_nodes
            .iter()
            .find(|n| n.role() == Role::Button)
            .expect("toggle button");
        assert_eq!(open_btn.is_expanded(), Some(true));
        let list = open_nodes
            .iter()
            .find(|n| n.role() == Role::List)
            .expect("step list");
        assert_eq!(list.size_of_set(), Some(3));
        let items: Vec<_> = open_nodes
            .iter()
            .filter(|n| n.role() == Role::ListItem)
            .collect();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].position_in_set(), Some(0));
        assert_eq!(items[0].label(), Some("Done: List the six row builders"));
        assert_eq!(items[1].position_in_set(), Some(1));
        assert_eq!(
            items[1].label(),
            Some("Under way: Write the row's stage list")
        );
        assert_eq!(items[2].position_in_set(), Some(2));
        assert_eq!(items[2].label(), Some("To do: Remove the six builders"));
    }
}
