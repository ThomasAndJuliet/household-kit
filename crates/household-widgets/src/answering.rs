// SPDX-License-Identifier: GPL-3.0-only

//! Which pointer press counts for a request place: one struct ([`Guard`]) that
//! remembers what was drawn where, in terms of what a press would do.
//!
//! **Rule:** a press counts if what is under it now has been drawn there, and
//! nothing else of the place's stood there in the last 200 ms (with `over`,
//! the page beneath counts as something else), and it is not the second click
//! of a double click (300 ms, 6 px) begun on something else.
//!
//! **Why:** a request can replace another, arrive over clickable content, or
//! shift its answers under the pointer just as a person clicks or between the
//! two clicks of a double click. Remembering each answer's box and the card's
//! box for 200 ms stops a stray press without adding delay where nothing stood.
//!
//! **Cases:**
//! - First request where nothing stood (`!over`): answered once drawn.
//! - Press before a target has been drawn (unseen, empty, or moved): refused.
//! - Replacement across a short empty gap (< 200 ms): waits until 200 ms pass.
//! - Same request whose answers move under the pointer: waits where another
//!   answer or the rest of the card stood; stationary answers stay clickable.
//! - Over clickable content (`over`): waits 200 ms, and a double click begun
//!   on the page beneath is refused.
//! - Refused click followed by a double-click second click: refused without
//!   restarting the 300 ms window, so steady clicking always gets through.
//! - Scrolling unchanged boxes: shifts what is remembered, never locks out.

use cosmic::iced::{Point, Rectangle, Vector};
use std::time::{Duration, Instant};

/// How long a replaced or shifted target ignores pointer presses at that spot.
pub(crate) const SETTLES: Duration = Duration::from_millis(200);

/// The toolkit's double-click time window (`mouse::Click` is not public).
pub(crate) const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(300);

/// The toolkit's double-click pointer distance threshold in logical pixels.
pub(crate) const DOUBLE_CLICK_DISTANCE: f32 = 6.0;

/// What a place drew on one frame: each answer's box before the card's box,
/// in content coordinates, at `scrolled`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame<T> {
    pub(crate) boxes: Vec<(T, Rectangle)>,
    pub(crate) scrolled: Vector,
}

impl<T> Default for Frame<T> {
    fn default() -> Self {
        Self {
            boxes: Vec::new(),
            scrolled: Vector::ZERO,
        }
    }
}

impl<T> Frame<T> {
    fn under(&self, at: Point) -> Option<&T> {
        let point = at + self.scrolled;
        self.boxes
            .iter()
            .find(|(_, b)| b.contains(point))
            .map(|(t, _)| t)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct LastPress<T> {
    target: Option<T>,
    at: Point,
    when: Instant,
}

/// Whether a pointer press may reach the place's content or must be captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum Decision {
    Allow,
    Refuse,
}

/// Remembers the frame last drawn, the frames of the last 200 ms with the time
/// until which each stood on screen, and the last pointer press.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Guard<T> {
    shown: Frame<T>,
    before: Vec<(Frame<T>, Instant)>,
    press: Option<LastPress<T>>,
}

impl<T> Default for Guard<T> {
    fn default() -> Self {
        Self {
            shown: Frame::default(),
            before: Vec::new(),
            press: None,
        }
    }
}

impl<T: Clone + PartialEq> Guard<T> {
    /// Record that `frame` was drawn at `at`.
    pub(crate) fn drawn(&mut self, frame: Frame<T>, at: Instant) {
        if frame.boxes == self.shown.boxes {
            self.shift_scroll(frame.scrolled - self.shown.scrolled);
            return;
        }
        let previous = std::mem::replace(&mut self.shown, frame);
        self.before
            .retain(|(_, until)| at.saturating_duration_since(*until) < SETTLES);
        self.before.push((previous, at));
    }

    /// Decide whether a pointer press at screen point `at` and time `now`
    /// counts, given the boxes currently laid out in `current`.
    pub(crate) fn press(
        &mut self,
        current: &Frame<T>,
        at: Point,
        now: Instant,
        over: bool,
    ) -> Decision {
        if current.boxes == self.shown.boxes {
            self.shift_scroll(current.scrolled - self.shown.scrolled);
        }
        let Some(target) = current.under(at) else {
            self.press = over.then_some(LastPress {
                target: None,
                at,
                when: now,
            });
            return Decision::Allow;
        };
        let drawn_there = self.shown.under(at) == Some(target);
        let something_else = self.before.iter().any(|(frame, until)| {
            now.saturating_duration_since(*until) < SETTLES
                && match frame.under(at) {
                    Some(there) => there != target,
                    None => over,
                }
        });
        let blocked = !drawn_there || something_else;
        let doubles = self.press.as_ref().is_some_and(|last| {
            last.target.as_ref() != Some(target)
                && now.saturating_duration_since(last.when) <= DOUBLE_CLICK_TIME
                && last.at.distance(at) < DOUBLE_CLICK_DISTANCE
        });
        if !doubles {
            self.press = Some(LastPress {
                target: (!blocked).then(|| target.clone()),
                at,
                when: now,
            });
        }
        if !blocked && !doubles {
            Decision::Allow
        } else {
            Decision::Refuse
        }
    }

    fn shift_scroll(&mut self, by: Vector) {
        if by == Vector::ZERO {
            return;
        }
        self.shown.scrolled += by;
        for (frame, _) in &mut self.before {
            frame.scrolled += by;
        }
        if let Some(last) = &mut self.press {
            last.at -= by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Target {
        Answer(u32, &'static str),
        Card(u32),
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
        Rectangle {
            x,
            y,
            width,
            height,
        }
    }

    fn empty_frame() -> Frame<Target> {
        Frame::default()
    }

    /// A card with two stacked answer rows (`Allow` at y+60, `Always` at y+100).
    fn card_frame(key: u32, top: f32, scrolled: Vector) -> Frame<Target> {
        Frame {
            boxes: vec![
                (
                    Target::Answer(key, "Allow"),
                    rect(16.0, top + 60.0, 90.0, 32.0),
                ),
                (
                    Target::Answer(key, "Always"),
                    rect(16.0, top + 100.0, 120.0, 32.0),
                ),
                (Target::Card(key), rect(0.0, top, 260.0, 148.0)),
            ],
            scrolled,
        }
    }

    const ALLOW_PT: Point = Point::new(40.0, 76.0);

    fn run_changes(changes: &[(u64, Frame<Target>)], pressed: u64, over: bool) -> Decision {
        let start = Instant::now();
        let mut guard = Guard::default();
        for (at, frame) in changes {
            guard.drawn(frame.clone(), start + ms(*at));
        }
        let last = changes.last().expect("at least one change").1.clone();
        guard.press(&last, ALLOW_PT, start + ms(pressed), over)
    }

    #[test]
    fn settles_first_request_gap_unpainted_and_moving_answers() {
        let a = card_frame(1, 0.0, Vector::ZERO);
        let b = card_frame(2, 0.0, Vector::ZERO);

        // Unpainted request (from unseen or from empty) is always refused
        let start = Instant::now();
        let mut fresh = Guard::default();
        assert_eq!(fresh.press(&a, ALLOW_PT, start, false), Decision::Refuse);
        fresh.drawn(empty_frame(), start);
        assert_eq!(
            fresh.press(&a, ALLOW_PT, start + ms(500), false),
            Decision::Refuse
        );

        // First request where nothing stood: immediate unless over clickable content
        for (over, expected) in [(false, Decision::Allow), (true, Decision::Refuse)] {
            assert_eq!(
                run_changes(&[(0, empty_frame()), (1000, a.clone())], 1000, over),
                expected,
                "over={over}"
            );
            assert_eq!(
                run_changes(&[(0, empty_frame()), (1000, a.clone())], 1200, over),
                Decision::Allow
            );
        }

        // Replacing another request: 199 ms refused, 200 ms allowed
        assert_eq!(
            run_changes(&[(0, a.clone()), (1000, b.clone())], 1199, false),
            Decision::Refuse
        );
        assert_eq!(
            run_changes(&[(0, a.clone()), (1000, b.clone())], 1200, false),
            Decision::Allow
        );

        // 50 ms gap after previous request went: waits until 200 ms after previous left
        assert_eq!(
            run_changes(
                &[(0, a.clone()), (1000, empty_frame()), (1050, b.clone())],
                1199,
                false
            ),
            Decision::Refuse
        );
        assert_eq!(
            run_changes(
                &[(0, a.clone()), (1000, empty_frame()), (1050, b.clone())],
                1200,
                false
            ),
            Decision::Allow
        );

        // Same request: card lifts 30 px so Always now covers lower part of Allow
        let lifted = card_frame(1, -30.0, Vector::ZERO);
        let overlap = Point::new(40.0, 82.0); // was Allow (60..92), now Always (70..102)
        let mut guard = Guard::default();
        guard.drawn(a.clone(), start);
        guard.drawn(lifted.clone(), start + ms(1000));
        assert_eq!(
            guard.press(&lifted, overlap, start + ms(1199), false),
            Decision::Refuse
        );
        assert_eq!(
            guard.press(&lifted, overlap, start + ms(1501), false),
            Decision::Allow
        );

        // Same request: card grows downward only; stationary Allow answers immediately
        let mut grown = a.clone();
        grown.boxes[2].1.height = 180.0;
        assert_eq!(
            run_changes(&[(0, a.clone()), (1000, grown)], 1010, false),
            Decision::Allow
        );

        // Left and returned within 200 ms: still settles
        assert_eq!(
            run_changes(
                &[(0, a.clone()), (1000, b.clone()), (1100, a.clone())],
                1150,
                false
            ),
            Decision::Refuse
        );
    }

    #[test]
    fn double_click_rules_underlying_page_and_manual_scrolling() {
        let start = Instant::now();
        let a = card_frame(1, 0.0, Vector::ZERO);
        let b = card_frame(2, 0.0, Vector::ZERO);

        let second = |first: &Frame<Target>, after: u64, away: f32| {
            let mut guard = Guard::default();
            guard.drawn(first.clone(), start);
            assert_eq!(
                guard.press(first, ALLOW_PT, start + ms(1000), false),
                Decision::Allow
            );
            guard.drawn(b.clone(), start + ms(1010));
            guard.press(
                &b,
                Point::new(ALLOW_PT.x + away, ALLOW_PT.y),
                start + ms(1000 + after),
                false,
            )
        };
        assert_eq!(second(&a, 250, 0.0), Decision::Refuse);
        assert_eq!(second(&a, 300, 5.0), Decision::Refuse);
        assert_eq!(second(&a, 301, 0.0), Decision::Allow);
        assert_eq!(second(&a, 250, 7.0), Decision::Allow);
        assert_eq!(second(&b, 20, 0.0), Decision::Allow);

        // Refused click 1 blocks double click without resetting 300 ms window
        let mut guard = Guard::default();
        guard.drawn(a.clone(), start);
        guard.drawn(b.clone(), start + ms(1000));
        let results =
            [1100, 1250, 1390, 1401].map(|at| guard.press(&b, ALLOW_PT, start + ms(at), false));
        assert_eq!(
            results,
            [
                Decision::Refuse,
                Decision::Refuse,
                Decision::Refuse,
                Decision::Allow
            ]
        );

        // Double click begun on underlying page (`over = true`)
        let mut guard = Guard::default();
        guard.drawn(empty_frame(), start);
        assert_eq!(
            guard.press(&empty_frame(), ALLOW_PT, start + ms(1000), true),
            Decision::Allow
        );
        guard.drawn(a.clone(), start + ms(1010));
        assert_eq!(
            guard.press(&a, ALLOW_PT, start + ms(1250), true),
            Decision::Refuse
        );
        assert_eq!(
            guard.press(&a, ALLOW_PT, start + ms(1301), true),
            Decision::Allow
        );

        // Scrolling unchanged boxes moves what is remembered without locking out
        let mut guard = Guard::default();
        let un_scrolled = card_frame(1, 200.0, Vector::ZERO);
        let scrolled = card_frame(1, 200.0, Vector::new(0.0, 200.0));
        guard.drawn(un_scrolled, start);
        guard.drawn(scrolled.clone(), start + ms(1000));
        assert_eq!(
            guard.press(&scrolled, ALLOW_PT, start + ms(1010), false),
            Decision::Allow
        );
    }

    /// Deterministic PRNG for property testing with no external dependency.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn range(&mut self, bound: u64) -> u64 {
            self.next() % bound
        }
    }

    /// Uncompressed whole-history oracle for the specification sentence:
    /// every drawn interval `(end, boxes_in_screen_coords)` is kept forever
    /// without pruning or sharing `Guard`'s representation.
    type ScreenBoxes = Vec<(Target, Rectangle)>;

    struct WholeHistory {
        /// `(until_ms, screen_boxes)` in chronological order; the last entry
        /// has `until_ms = None` and is what is currently on screen.
        intervals: Vec<(Option<u64>, ScreenBoxes)>,
        /// Content boxes and scroll offset of the currently shown frame.
        shown_boxes: ScreenBoxes,
        shown_scrolled: Vector,
        /// Every press that was not itself refused as a double click.
        anchors: Vec<(Option<Target>, Point, u64)>,
    }

    impl WholeHistory {
        fn new() -> Self {
            Self {
                intervals: vec![(None, Vec::new())],
                shown_boxes: Vec::new(),
                shown_scrolled: Vector::ZERO,
                anchors: Vec::new(),
            }
        }

        fn screen_boxes(frame: &Frame<Target>) -> Vec<(Target, Rectangle)> {
            frame
                .boxes
                .iter()
                .map(|(t, b)| {
                    (
                        t.clone(),
                        Rectangle {
                            x: b.x - frame.scrolled.x,
                            y: b.y - frame.scrolled.y,
                            width: b.width,
                            height: b.height,
                        },
                    )
                })
                .collect()
        }

        fn under(boxes: &[(Target, Rectangle)], at: Point) -> Option<&Target> {
            boxes.iter().find(|(_, b)| b.contains(at)).map(|(t, _)| t)
        }

        fn shift(&mut self, by: Vector) {
            if by == Vector::ZERO {
                return;
            }
            self.shown_scrolled += by;
            for (_, boxes) in &mut self.intervals {
                for (_, b) in boxes {
                    b.x -= by.x;
                    b.y -= by.y;
                }
            }
            for (_, at, _) in &mut self.anchors {
                *at -= by;
            }
        }

        fn record_draw(&mut self, frame: &Frame<Target>, t: u64) {
            if frame.boxes == self.shown_boxes {
                self.shift(frame.scrolled - self.shown_scrolled);
                return;
            }
            if let Some(last) = self.intervals.last_mut() {
                last.0 = Some(t);
            }
            self.intervals.push((None, Self::screen_boxes(frame)));
            self.shown_boxes = frame.boxes.clone();
            self.shown_scrolled = frame.scrolled;
        }

        /// Check the one-sentence rule directly against the entire history:
        /// a press counts iff what is under it now has been drawn there,
        /// nothing else of the place's (or the page beneath when `over`)
        /// stood there in the last 200 ms, and it is not a double click from
        /// something else.
        fn decide(&mut self, current: &Frame<Target>, at: Point, t: u64, over: bool) -> Decision {
            if current.boxes == self.shown_boxes {
                self.shift(current.scrolled - self.shown_scrolled);
            }
            let current_screen = Self::screen_boxes(current);
            let Some(target) = Self::under(&current_screen, at).cloned() else {
                if over {
                    self.anchors.push((None, at, t));
                } else {
                    self.anchors.clear();
                }
                return Decision::Allow;
            };

            let drawn_there = self
                .intervals
                .last()
                .and_then(|(_, boxes)| Self::under(boxes, at))
                == Some(&target);

            let something_else = self.intervals.iter().any(|(until, boxes)| {
                let in_last_200ms = match until {
                    None => false,
                    Some(end) => t.saturating_sub(*end) < 200,
                };
                if !in_last_200ms {
                    return false;
                }
                match Self::under(boxes, at) {
                    Some(other) => *other != target,
                    None => over,
                }
            });

            let blocked = !drawn_there || something_else;
            let doubles = self.anchors.last().is_some_and(|(prev, prev_at, when)| {
                prev.as_ref() != Some(&target)
                    && t.saturating_sub(*when) <= 300
                    && prev_at.distance(at) < DOUBLE_CLICK_DISTANCE
            });
            if !doubles {
                self.anchors
                    .push(((!blocked).then(|| target.clone()), at, t));
            }
            if !blocked && !doubles {
                Decision::Allow
            } else {
                Decision::Refuse
            }
        }
    }

    #[test]
    fn property_whole_history_matches_rule_and_steady_clicking_succeeds() {
        let base = Instant::now();
        for seed in 1_u64..=80 {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let over = seed % 2 == 0;
            let mut guard: Guard<Target> = Guard::default();
            let mut oracle = WholeHistory::new();
            let mut t = 0_u64;
            let mut scrolled = Vector::ZERO;
            let mut current = empty_frame();

            for _step in 0..220 {
                t += rng.range(160);
                let now = base + ms(t);
                match rng.range(6) {
                    // Request arrives, moves its answers, changes request, or leaves
                    0 | 1 => {
                        current = if rng.range(4) == 0 {
                            Frame {
                                boxes: Vec::new(),
                                scrolled,
                            }
                        } else {
                            let id = (rng.range(3) + 1) as u32;
                            let top = (rng.range(4) as f32) * 15.0;
                            card_frame(id, top, scrolled)
                        };
                        // Sometimes leave unpainted so a press hits before redraw
                        if rng.range(5) != 0 {
                            oracle.record_draw(&current, t);
                            guard.drawn(current.clone(), now);
                        }
                    }
                    // Redraw whatever is currently laid out
                    2 => {
                        oracle.record_draw(&current, t);
                        guard.drawn(current.clone(), now);
                    }
                    // Manual scroll (with or without immediate redraw)
                    3 => {
                        let dy = ((rng.range(5) as i64) - 2) as f32 * 25.0;
                        scrolled.y = (scrolled.y + dy).max(0.0);
                        current.scrolled = scrolled;
                        if rng.range(2) == 0 {
                            oracle.record_draw(&current, t);
                            guard.drawn(current.clone(), now);
                        }
                    }
                    // Pointer press on an answer, on the card body, or outside
                    _ => {
                        let at =
                            Point::new((rng.range(7) as f32) * 45.0, (rng.range(10) as f32) * 20.0);
                        let actual = guard.press(&current, at, now, over);
                        let expected = oracle.decide(&current, at, t, over);
                        assert_eq!(
                            actual, expected,
                            "seed={seed} t={t} over={over} at={at:?} scrolled={scrolled:?}"
                        );
                    }
                }
            }

            // Liveness: standing still with a drawn request, steady clicking
            // every 50 ms on Allow is always answered within 600 ms.
            let steady = card_frame(99, 0.0, Vector::ZERO);
            t += 10;
            guard.drawn(steady.clone(), base + ms(t));
            let mut answered = false;
            for _ in 0..14 {
                t += 50;
                if guard.press(&steady, ALLOW_PT, base + ms(t), over) == Decision::Allow {
                    answered = true;
                    break;
                }
            }
            assert!(answered, "seed={seed}: steady clicking must get through");
        }
    }
}
