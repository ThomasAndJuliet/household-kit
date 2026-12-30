// SPDX-License-Identifier: GPL-3.0-only

//! The busy mark: libcosmic's spinner and indeterminate bar, moving in
//! steps of [`RATE`] a second instead of at the display's rate, and still
//! while their window is behind others.
//!
//! # Why
//!
//! libcosmic's indeterminate spinner and bar ask for the next frame on
//! every frame they see, and iced redraws the whole window for it. A busy
//! mark shown for as long as an agent works (hours) kept a window and the
//! compositor drawing 30 to 40 frames a second (measured 28 Nov 2026 on
//! one desktop: about 60% of a low-clocked GPU, against 16% with nothing
//! running).
//!
//! # How
//!
//! [`spinner`] and [`bar`] are libcosmic's own widgets, drawn as they
//! are: this module paints nothing. Round each one is a stepper that hands
//! it a frame (`RedrawRequested`) only at a step: a moment `EPOCH + k/RATE`
//! on one grid shared by every busy mark in the process, so that several
//! marks in a window share each frame rather than each asking for its own.
//! At a step the stepper asks the window's frame policy for the next one,
//! as [`Kind::Motion`](crate::frames::Kind::Motion) (see [`crate::frames`]):
//!
//! - granted (the window is in front, idle or not): it hands libcosmic's
//!   widget the frame, so the widget moves on, and replaces the widget's
//!   own request for the next frame by the claimed step;
//! - refused (the window is behind others, or hidden): it asks for nothing,
//!   and the mark rests at one pose: the first refused step sets libcosmic's
//!   widget to a fresh state handed a single frame `POSE` on, a legible
//!   arc (or bar) rather than wherever the last step left it, which at the
//!   turn of the spinner's arc is a dot. When the window comes to the front
//!   again, its owner asks for a frame, and the mark moves on from the pose.
//!
//! A frame the window draws for another reason between steps (terminal
//! output, a caret) reaches the stepper too; it hands it on to nothing and
//! asks for its step again, so the mark still moves only at steps.
//!
//! libcosmic's indeterminate animation advances by the time between the
//! frames it is handed (`progress_bar::animation::Animation::
//! timed_transition`), so at ten steps a second it follows the same path
//! in coarser steps: a turn of the spinner's arc takes two seconds, about
//! 18° a step. Its determinate bar is different: it chases a new value by
//! at most 1/60 s a frame, so it would move six times slower if stepped.
//! [`bar`] with a fraction is therefore libcosmic's determinate bar as it
//! is: its chase is a short run of frames that ends when it settles.
//!
//! # Example (checked by `busy_tests::the_steps_are_on_one_grid`)
//!
//! With [`RATE`] 10, a mark first drawn 1 234 ms after `EPOCH` claims
//! 1 300 ms; a frame at 1 250 ms (output) hands libcosmic nothing and asks
//! for 1 300 again; the frame at 1 300 hands it on and claims 1 400.
//! Another mark added at 1 260 ms claims 1 300 as well, so the two share it.

/// GPU-generated spinner coverage for independent native presentation.
#[cfg(feature = "spinner-gpu")]
pub mod raster;

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::renderer;
use cosmic::iced::advanced::widget::{Operation, Tree, Widget, tree};
use cosmic::iced::advanced::{Clipboard, Shell, mouse, overlay};
use cosmic::iced::{Color, Event, Length, Rectangle, Size, Vector, window};
use cosmic::widget::progress_bar::{circular::Circular, linear::Linear};
use cosmic::{Element, Renderer, Theme};

use crate::forward::InChild;
use crate::frames::{self, Kind};
use crate::text_style::TextStyle;

/// Number of 60 Hz poses in the spinner’s closed 24-second cycle.
pub const SPINNER_FRAME_COUNT: usize = 1440;

/// Select the same 60 Hz pose for native and fallback presenters. The full
/// animation closes after 24 seconds, including the accumulated arc offsets.
pub fn frame_index(elapsed: Duration) -> usize {
    ((elapsed.as_nanos() % 24_000_000_000) * 60 / 1_000_000_000) as usize
}

/// Start angle and sweep, in radians, for a sampled pose. The start is
/// measured clockwise from the positive x axis in screen coordinates and
/// normalized to [-π, π). The minimum nonzero sweep retains a round-cap dot.
pub fn arc_at_frame(index: usize) -> (f32, f32) {
    let tick = (index % SPINNER_FRAME_COUNT) as f32;
    let t = tick / 60.0;
    let cycle = (t / 1.5).floor() as u32;
    let fraction = (t / 1.5).fract();
    let easing = fraction * fraction * fraction * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let sweep = 0.875 * easing;
    let offset = t / 2.0 + (cycle / 2) as f32 * 0.875;
    let expanding = cycle.is_multiple_of(2);
    let start = std::f32::consts::TAU * (offset + if expanding { 0.0 } else { sweep })
        - std::f32::consts::FRAC_PI_2;
    let span =
        std::f32::consts::TAU * ((if expanding { sweep } else { 0.875 - sweep }) + f32::EPSILON);
    (
        (start + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI,
        span,
    )
}

#[cfg(test)]
mod spinner_phase_tests {
    use super::{arc_at_frame, frame_index};
    use std::{f32::consts::PI, time::Duration};

    #[test]
    fn sampled_arc_follows_known_expansion_and_contraction_poses() {
        // Halfway through expansion the smootherstep is 1/2; halfway
        // through contraction the leading end has advanced by the same amount.
        for (frame, expected_start, expected_sweep) in [
            (0, -0.5 * PI, 0.0),
            (45, 0.25 * PI, 0.875 * PI),
            (90, PI, 1.75 * PI),
            (135, 2.625 * PI, 0.875 * PI),
        ] {
            let (start, sweep) = arc_at_frame(frame);
            let difference = (start - expected_start + PI).rem_euclid(2.0 * PI) - PI;
            assert!(difference.abs() < 0.0001, "frame {frame}");
            assert!((sweep - expected_sweep).abs() < 0.0001, "frame {frame}");
        }
        assert_eq!(frame_index(Duration::from_secs(24)), 0);
        assert_eq!(frame_index(Duration::from_millis(23_999)), 1439);
        assert_eq!(arc_at_frame(1440), arc_at_frame(0));
        for frame in 0..super::SPINNER_FRAME_COUNT {
            let (start, sweep) = arc_at_frame(frame);
            assert!((-PI..PI).contains(&start), "frame {frame}: {start}");
            assert!(start + sweep > start, "frame {frame} loses its dot");
        }
    }
}

/// The busy mark's steps a second
pub const RATE: u32 = 10;

/// How far into libcosmic's animation, from its start, a held mark rests:
/// a little past halfway through its first expansion (1.5 s, libcosmic's
/// cycle, for the spinner and the bar alike), where the spinner's arc is
/// about half its ring and the bar about half its track. libcosmic's
/// animation runs by the time of the frames it is handed, from when its
/// state was made, so a fresh state handed one frame this far on is at this
/// pose: drawn by libcosmic, as every step is
/// (`busy_tests::a_held_mark_rests_at_a_legible_pose` measures it)
const POSE: Duration = Duration::from_millis(820);

/// The time between steps
const STEP: Duration = Duration::from_nanos(1_000_000_000 / RATE as u64);

/// Where every busy mark's grid of steps starts: once per process
static EPOCH: LazyLock<Instant> = LazyLock::new(Instant::now);

/// The next shared busy-mark frame, for custom indicators that share these
/// redraws while choosing their own window frame policy.
pub fn next_step_at(now: Instant) -> Instant {
    next_step(*EPOCH, now)
}

/// The first step after `now` on the grid that starts at `epoch`
fn next_step(epoch: Instant, now: Instant) -> Instant {
    let step = STEP.as_nanos();
    let steps = now.saturating_duration_since(epoch).as_nanos() / step + 1;
    epoch + Duration::from_nanos(u64::try_from(steps * step).unwrap_or(u64::MAX))
}

/// A busy mark's geometry: how far across it is, and from that its stroke.
/// It is said here once. The spinner drawn in the window ([`Spinner`]) and
/// the mark drawn on a surface of its own (`raster::frames`, with the
/// feature `spinner-gpu`) are both made from one of these, so the two are
/// the same mark at every interface size; an application that shows the
/// second and falls back to the first gives both the same value
/// ([`Spinner::mark`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    size: f32,
}

impl Mark {
    /// How far across the mark is, which is also its box
    pub fn size(self) -> f32 {
        self.size
    }

    /// The mark's stroke: an eighth of the size and a half, which is both
    /// of the design's drawings exactly (2.5 at 16, 3 at 20). A mark of one
    /// size has one stroke, whichever relation gave it the size.
    pub fn stroke(self) -> f32 {
        self.size / 8.0 + 0.5
    }

    /// The radius of the ring the stroke is drawn along: the stroke's
    /// outer edge is the mark's size, as the toolkit's spinner draws it
    pub fn radius(self) -> f32 {
        (self.size - self.stroke()) / 2.0
    }

    /// The toolkit's spinner `circular` with this geometry
    fn set(self, circular: Circular<Theme>) -> Circular<Theme> {
        circular.size(self.size).bar_height(self.stroke())
    }
}

/// libcosmic's indeterminate spinner, as a busy mark: see the module's
/// description.
///
/// Its size is an icon's, a relation to the text it stands beside
/// ([`crate::text_style`], "An icon beside a text follows the text"):
/// letter-sized unless it is said to be line-sized. The design draws the
/// busy mark at both, at an interface size of 14: 16 across with a stroke
/// of 2.5, and 20 across with a stroke of 3 ([`Mark`]). The mark's box is
/// its size and stays so while it turns: it never moves what is round it.
#[must_use]
pub struct Spinner {
    inner: Circular<Theme>,
    mark: Mark,
    beside: TextStyle,
}

/// The busy mark as a spinner, letter-sized beside a text of the style
/// `beside`
pub fn spinner(beside: TextStyle) -> Spinner {
    let mark = Mark {
        size: f32::from(beside.letter_sized()),
    };
    Spinner {
        inner: mark.set(Circular::new()),
        mark,
        beside,
    }
}

impl Spinner {
    /// The mark line-sized beside its text: for where it stands as an
    /// information icon does, or in a group that must match
    pub fn line_sized(self) -> Self {
        let mark = Mark {
            size: f32::from(self.beside.line_sized()),
        };
        Self {
            inner: mark.set(self.inner),
            mark,
            ..self
        }
    }

    /// The geometry of this spinner, for the same mark drawn elsewhere
    pub fn mark(&self) -> Mark {
        self.mark
    }

    /// The mark at a size of the test's own, with the toolkit's stroke for
    /// that size: a large one whose pose can be read from what is drawn
    #[cfg(test)]
    pub(crate) fn sized(self, size: f32) -> Self {
        Self {
            inner: Circular::new().size(size),
            ..self
        }
    }

    /// libcosmic's [`Circular::track_color`]
    pub fn track_color(self, color: impl Into<Color>) -> Self {
        Self {
            inner: self.inner.track_color(color),
            ..self
        }
    }
}

impl<'a, M: Clone + 'a> From<Spinner> for Element<'a, M> {
    fn from(spinner: Spinner) -> Self {
        Element::new(Stepped {
            content: spinner.inner.into(),
        })
    }
}

/// libcosmic's progress bar: indeterminate, as a busy mark, when the
/// fraction done is not known; determinate, as libcosmic has it, when it is
#[must_use]
pub struct Bar {
    inner: Linear<Theme>,
    busy: bool,
}

/// A bar for `progress`, the fraction done (0 to 1) if known: see [`Bar`]
pub fn bar(progress: Option<f32>) -> Bar {
    match progress {
        Some(done) => Bar {
            inner: Linear::new().progress(done),
            busy: false,
        },
        None => Bar {
            inner: Linear::new(),
            busy: true,
        },
    }
}

impl Bar {
    /// libcosmic's [`Linear::width`]
    pub fn width(self, width: impl Into<Length>) -> Self {
        Self {
            inner: self.inner.width(width),
            ..self
        }
    }

    /// libcosmic's [`Linear::girth`]
    pub fn girth(self, girth: impl Into<Length>) -> Self {
        Self {
            inner: self.inner.girth(girth),
            ..self
        }
    }
}

impl<'a, M: Clone + 'a> From<Bar> for Element<'a, M> {
    fn from(bar: Bar) -> Self {
        if bar.busy {
            Element::new(Stepped {
                content: bar.inner.into(),
            })
        } else {
            bar.inner.into()
        }
    }
}

/// A libcosmic animation handed frames only at the busy mark's steps
struct Stepped<'a, M> {
    content: Element<'a, M>,
}

/// The step a mark waits for (`None` until its first frame), and whether
/// it is holding still at its resting pose
#[derive(Clone, Copy, Debug, Default)]
struct Due(Option<Instant>, bool);

impl<M> Widget<M, Theme, Renderer> for Stepped<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Due>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Due::default())
    }

    forward_widget!(M, Theme, Renderer; children, diff, size, layout, operate, draw, mouse_interaction, overlay, drag_destinations);

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };
        let due = tree.state.downcast_mut::<Due>();
        // Between steps, the step waited for is asked for again, as this
        // frame took the request; at a step (or the first frame), the next
        let between = due.0.filter(|step| now < step);
        let next = between.unwrap_or_else(|| next_step_at(*now));
        if frames::request(shell, Kind::Motion, next) {
            // At a step: libcosmic's widget moves on, and the next step is
            // asked for in place of its own next frame
            if between.is_none() {
                due.0 = Some(next);
                due.1 = false;
                frames::ignoring_requests(shell, |shell| {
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
                });
            }
        } else if !due.1 {
            // Held from now on: at the resting pose, not wherever the last
            // step left it (a dot, at the turn of its arc)
            due.1 = true;
            tree.children = self.children();
            let posed = Event::Window(window::Event::RedrawRequested(Instant::now() + POSE));
            frames::ignoring_requests(shell, |shell| {
                self.content.as_widget_mut().update_in(
                    &mut tree.children,
                    &posed,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            });
        }
    }
}

#[cfg(test)]
#[path = "busy_tests.rs"]
mod busy_tests;
