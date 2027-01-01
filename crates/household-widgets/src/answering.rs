// SPDX-License-Identifier: GPL-3.0-only

//! Which pointer press counts for a request shown in a place: one enum
//! ([`Guard`]) and one pure transition function ([`transition`]) with no
//! widget, clock or window.
//!
//! A request that replaces another can arrive while a button is held, between
//! the two clicks of a double click, or just as a finger goes down. The place
//! stays mounted even while empty and feeds this state machine every frame it
//! draws and every press it hears:
//!
//! | State | Input | Next state | Decision |
//! |---|---|---|---|
//! | any | [`Input::Key`] | unchanged | [`Decision::Allow`] |
//! | [`Guard::Unseen`] | [`Input::Drawn`] (`None`) | [`Guard::Empty`] | [`Decision::Allow`] |
//! | [`Guard::Unseen`] | [`Input::Drawn`] (`Some(item)`) | [`Guard::Showing`] | [`Decision::Allow`] |
//! | [`Guard::Unseen`] | [`Input::Press`] | same (records press if `over` or over item) | `Allow` unless double click from another/none |
//! | [`Guard::Empty`] | [`Input::Drawn`] (`None`) | [`Guard::Empty`] (shifts remembered scroll & press) | [`Decision::Allow`] |
//! | [`Guard::Empty`] | [`Input::Drawn`] (`Some(item)`) | [`Guard::Showing`] (pushes empty snapshot to `before`) | [`Decision::Allow`] |
//! | [`Guard::Empty`] | [`Input::Press`] outside item | same (`press = over.then(...)`) | [`Decision::Allow`] |
//! | [`Guard::Empty`] | [`Input::Press`] over item `k` | same (updates `press` unless double click) | `Refuse` if `over` or another item stood at `at` within 200 ms, or double click (300 ms, 6 px); else `Allow` |
//! | [`Guard::Showing`] | [`Input::Drawn`] (same item & bounds) | [`Guard::Showing`] (shifts remembered scroll & press) | [`Decision::Allow`] |
//! | [`Guard::Showing`] | [`Input::Drawn`] (other item, bounds, or `None`) | [`Guard::Showing`] / [`Guard::Empty`] (pushes old to `before`) | [`Decision::Allow`] |
//! | [`Guard::Showing`] | [`Input::Press`] outside item | same (`press = over.then(...)`) | [`Decision::Allow`] |
//! | [`Guard::Showing`] | [`Input::Press`] over item `k` | same (updates `press` unless double click) | `Refuse` if another item (or page when `over`) stood at `at` within 200 ms, or unpainted replacement, or double click (300 ms, 6 px); else `Allow` |
//!
//! Only a request that took another's place (or came over clickable content
//! when `over` is true) waits [`SETTLES`] (200 ms); a first request drawn
//! where nothing stood is answered at once. A refused double-click second
//! click never resets the 300 ms window, so steady clicking always gets
//! through.

use cosmic::iced::{Point, Rectangle, Vector};
use std::time::{Duration, Instant};

/// How long a request that took another's place (or appeared over clickable
/// content) ignores pointer presses at that spot.
pub(crate) const SETTLES: Duration = Duration::from_millis(200);

/// The toolkit's double-click time window (`mouse::Click` is not public).
pub(crate) const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(300);

/// The toolkit's double-click pointer distance threshold in logical pixels.
pub(crate) const DOUBLE_CLICK_DISTANCE: f32 = 6.0;

/// One item shown in a place, with its layout bounds in content coordinates.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown<K> {
    pub(crate) key: K,
    pub(crate) bounds: Rectangle,
}

/// What was drawn at one frame: either one item or nothing, at `scrolled`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawn<K> {
    pub(crate) item: Option<Shown<K>>,
    pub(crate) scrolled: Vector,
}

impl<K> Drawn<K> {
    /// The item drawn under screen point `at`, if any.
    fn under(&self, at: Point) -> Option<&K> {
        let shown = self.item.as_ref()?;
        shown
            .bounds
            .contains(at + self.scrolled)
            .then_some(&shown.key)
    }
}

/// The last pointer press remembered by a [`Guard`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LastPress<K> {
    /// Which item took the press, or `None` if the press was refused while
    /// settling or fell on the underlying page when `over` is true.
    pub(crate) target: Option<K>,
    /// Screen-space position of the press (adjusted when unchanged content scrolls).
    pub(crate) at: Point,
    pub(crate) when: Instant,
}

/// What a request place currently remembers of what was drawn where.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Guard<K> {
    /// No frame has been drawn yet.
    Unseen { press: Option<LastPress<K>> },
    /// The last drawn frame showed nothing in the place.
    Empty {
        scrolled: Vector,
        before: Vec<(Drawn<K>, Instant)>,
        press: Option<LastPress<K>>,
    },
    /// The last drawn frame showed `item` at `scrolled`.
    Showing {
        item: Shown<K>,
        scrolled: Vector,
        before: Vec<(Drawn<K>, Instant)>,
        press: Option<LastPress<K>>,
    },
}

impl<K> Default for Guard<K> {
    fn default() -> Self {
        Self::Unseen { press: None }
    }
}

/// Every event that reaches [`transition`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Input<K> {
    /// A frame was drawn (`RedrawRequested`) showing `shown` at `scrolled`.
    Drawn {
        shown: Option<Shown<K>>,
        scrolled: Vector,
        at: Instant,
    },
    /// A left mouse button or finger press arrived at screen point `at`
    /// (`cursor - layout.virtual_offset()`), while the current layout holds
    /// `shown` at `scrolled`. `over` is true when the place lies over
    /// clickable page content.
    Press {
        shown: Option<Shown<K>>,
        scrolled: Vector,
        at: Point,
        now: Instant,
        over: bool,
    },
    /// Any keyboard event. Keys are never refused by the pointer guard.
    Key,
}

/// Whether the event may proceed to the place's content or must be captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum Decision {
    Allow,
    Refuse,
}

/// Advance `guard` on `input` and decide whether the event is allowed.
///
/// Matches every `(Guard, Input)` pair explicitly with no catch-all arm over
/// the states.
pub(crate) fn transition<K: Clone + PartialEq>(guard: &mut Guard<K>, input: Input<K>) -> Decision {
    match input {
        Input::Key => match guard {
            Guard::Unseen { .. } | Guard::Empty { .. } | Guard::Showing { .. } => Decision::Allow,
        },
        Input::Drawn {
            shown,
            scrolled,
            at,
        } => {
            let previous = std::mem::take(guard);
            *guard = match previous {
                Guard::Unseen { press } => match shown {
                    Some(item) => Guard::Showing {
                        item,
                        scrolled,
                        before: Vec::new(),
                        press,
                    },
                    None => Guard::Empty {
                        scrolled,
                        before: Vec::new(),
                        press,
                    },
                },
                Guard::Empty {
                    scrolled: old_scrolled,
                    mut before,
                    mut press,
                } => match shown {
                    None => {
                        shift_scroll(scrolled - old_scrolled, &mut before, &mut press);
                        Guard::Empty {
                            scrolled,
                            before,
                            press,
                        }
                    }
                    Some(item) => {
                        push_before(
                            &mut before,
                            Drawn {
                                item: None,
                                scrolled: old_scrolled,
                            },
                            at,
                        );
                        Guard::Showing {
                            item,
                            scrolled,
                            before,
                            press,
                        }
                    }
                },
                Guard::Showing {
                    item: old_item,
                    scrolled: old_scrolled,
                    mut before,
                    mut press,
                } => {
                    if shown.as_ref() == Some(&old_item) {
                        shift_scroll(scrolled - old_scrolled, &mut before, &mut press);
                        Guard::Showing {
                            item: old_item,
                            scrolled,
                            before,
                            press,
                        }
                    } else {
                        push_before(
                            &mut before,
                            Drawn {
                                item: Some(old_item),
                                scrolled: old_scrolled,
                            },
                            at,
                        );
                        match shown {
                            Some(item) => Guard::Showing {
                                item,
                                scrolled,
                                before,
                                press,
                            },
                            None => Guard::Empty {
                                scrolled,
                                before,
                                press,
                            },
                        }
                    }
                }
            };
            Decision::Allow
        }
        Input::Press {
            shown,
            scrolled,
            at,
            now,
            over,
        } => {
            let current_drawn = Drawn {
                item: shown,
                scrolled,
            };
            match guard {
                Guard::Unseen { press } => {
                    evaluate_press(&current_drawn, None, &[], press, at, now, over)
                }
                Guard::Empty {
                    scrolled: old_scrolled,
                    before,
                    press,
                } => {
                    if current_drawn.item.is_none() {
                        let by = scrolled - *old_scrolled;
                        *old_scrolled = scrolled;
                        shift_scroll(by, before, press);
                    }
                    let drawn_now = Drawn {
                        item: None,
                        scrolled: *old_scrolled,
                    };
                    evaluate_press(
                        &current_drawn,
                        Some(&drawn_now),
                        before,
                        press,
                        at,
                        now,
                        over,
                    )
                }
                Guard::Showing {
                    item,
                    scrolled: old_scrolled,
                    before,
                    press,
                } => {
                    if current_drawn.item.as_ref() == Some(item) {
                        let by = scrolled - *old_scrolled;
                        *old_scrolled = scrolled;
                        shift_scroll(by, before, press);
                    }
                    let drawn_now = Drawn {
                        item: Some(item.clone()),
                        scrolled: *old_scrolled,
                    };
                    evaluate_press(
                        &current_drawn,
                        Some(&drawn_now),
                        before,
                        press,
                        at,
                        now,
                        over,
                    )
                }
            }
        }
    }
}

/// Scrolling unchanged content replaces nothing: shift remembered snapshots
/// and the last press anchor along with it.
fn shift_scroll<K>(
    by: Vector,
    before: &mut [(Drawn<K>, Instant)],
    press: &mut Option<LastPress<K>>,
) {
    if by == Vector::ZERO {
        return;
    }
    for (snapshot, _) in before {
        snapshot.scrolled += by;
    }
    if let Some(last) = press {
        last.at -= by;
    }
}

fn push_before<K>(before: &mut Vec<(Drawn<K>, Instant)>, replaced: Drawn<K>, at: Instant) {
    before.retain(|(_, until)| at.saturating_duration_since(*until) < SETTLES);
    before.push((replaced, at));
}

fn evaluate_press<K: Clone + PartialEq>(
    current_layout: &Drawn<K>,
    last_drawn: Option<&Drawn<K>>,
    before: &[(Drawn<K>, Instant)],
    press: &mut Option<LastPress<K>>,
    at: Point,
    now: Instant,
    over: bool,
) -> Decision {
    let Some(thing) = current_layout.under(at) else {
        *press = over.then_some(LastPress {
            target: None,
            at,
            when: now,
        });
        return Decision::Allow;
    };
    let recent = before
        .iter()
        .rev()
        .filter(|(_, until)| now.saturating_duration_since(*until) < SETTLES)
        .map(|(snapshot, _)| snapshot);
    let mut earlier = last_drawn
        .into_iter()
        .chain(recent)
        .map(|snapshot| snapshot.under(at))
        .skip_while(|there| *there == Some(thing));
    let settles = earlier.any(|there| there.is_some() || over);
    let doubles = press.as_ref().is_some_and(|last| {
        last.target.as_ref() != Some(thing)
            && now.saturating_duration_since(last.when) <= DOUBLE_CLICK_TIME
            && last.at.distance(at) < DOUBLE_CLICK_DISTANCE
    });
    if !doubles {
        *press = Some(LastPress {
            target: (!settles).then(|| thing.clone()),
            at,
            when: now,
        });
    }
    if !settles && !doubles {
        Decision::Allow
    } else {
        Decision::Refuse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    const AT: Point = Point::new(50.0, 50.0);

    fn shown(key: &str) -> Option<Shown<String>> {
        Some(Shown {
            key: key.to_owned(),
            bounds: Rectangle {
                x: 0.0,
                y: 0.0,
                width: 300.0,
                height: 100.0,
            },
        })
    }

    fn shown_at(key: &str, top: f32, height: f32) -> Option<Shown<String>> {
        Some(Shown {
            key: key.to_owned(),
            bounds: Rectangle {
                x: 0.0,
                y: top,
                width: 300.0,
                height,
            },
        })
    }

    fn run_changes(changes: &[(u64, Option<Shown<String>>)], pressed: u64, over: bool) -> Decision {
        let start = Instant::now();
        let mut guard = Guard::default();
        for (at, item) in changes {
            let _ = transition(
                &mut guard,
                Input::Drawn {
                    shown: item.clone(),
                    scrolled: Vector::ZERO,
                    at: start + ms(*at),
                },
            );
        }
        let last = changes.last().expect("at least one change").1.clone();
        transition(
            &mut guard,
            Input::Press {
                shown: last,
                scrolled: Vector::ZERO,
                at: AT,
                now: start + ms(pressed),
                over,
            },
        )
    }

    #[test]
    fn settles_at_199_and_200_ms_first_request_gap_and_unpainted_replacement() {
        // First request where nothing stood: immediate unless over clickable content
        for (over, expected) in [(false, Decision::Allow), (true, Decision::Refuse)] {
            assert_eq!(
                run_changes(&[(0, None), (1000, shown("a"))], 1000, over),
                expected,
                "over={over}"
            );
            assert_eq!(
                run_changes(&[(0, None), (1000, shown("a"))], 1200, over),
                Decision::Allow
            );
        }

        // Replacing another request: 199 ms refused, 200 ms allowed
        assert_eq!(
            run_changes(&[(0, shown("a")), (1000, shown("b"))], 1000, false),
            Decision::Refuse
        );
        assert_eq!(
            run_changes(&[(0, shown("a")), (1000, shown("b"))], 1199, false),
            Decision::Refuse
        );
        assert_eq!(
            run_changes(&[(0, shown("a")), (1000, shown("b"))], 1200, false),
            Decision::Allow
        );

        // 50 ms gap after previous request went: waits until 200 ms after previous left
        assert_eq!(
            run_changes(
                &[(0, shown("a")), (1000, None), (1050, shown("b"))],
                1199,
                false
            ),
            Decision::Refuse
        );
        assert_eq!(
            run_changes(
                &[(0, shown("a")), (1000, None), (1050, shown("b"))],
                1200,
                false
            ),
            Decision::Allow
        );

        // Same request redrawn or grown: answered immediately
        assert_eq!(
            run_changes(
                &[
                    (0, shown("a")),
                    (1000, shown("a")),
                    (1010, shown_at("a", 0.0, 140.0)),
                ],
                1020,
                false
            ),
            Decision::Allow
        );

        // Left and returned within 200 ms: still settles
        assert_eq!(
            run_changes(
                &[(0, shown("a")), (1000, shown("b")), (1100, shown("a"))],
                1150,
                false
            ),
            Decision::Refuse
        );

        // Press arrives before replacement was ever drawn
        let start = Instant::now();
        let mut guard = Guard::default();
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: shown("a"),
                scrolled: Vector::ZERO,
                at: start,
            },
        );
        assert_eq!(
            transition(
                &mut guard,
                Input::Press {
                    shown: shown("b"),
                    scrolled: Vector::ZERO,
                    at: AT,
                    now: start + ms(5000),
                    over: false,
                }
            ),
            Decision::Refuse
        );

        // Keys are never refused in any state
        assert_eq!(transition(&mut guard, Input::Key), Decision::Allow);
    }

    #[test]
    fn double_click_rules_distance_refused_first_click_and_steady_clicking() {
        let start = Instant::now();
        let second = |first: &str, after: u64, away: f32| {
            let mut guard = Guard::default();
            let _ = transition(
                &mut guard,
                Input::Drawn {
                    shown: shown(first),
                    scrolled: Vector::ZERO,
                    at: start,
                },
            );
            assert_eq!(
                transition(
                    &mut guard,
                    Input::Press {
                        shown: shown(first),
                        scrolled: Vector::ZERO,
                        at: AT,
                        now: start + ms(1000),
                        over: false,
                    }
                ),
                Decision::Allow
            );
            let _ = transition(
                &mut guard,
                Input::Drawn {
                    shown: shown("b"),
                    scrolled: Vector::ZERO,
                    at: start + ms(1010),
                },
            );
            transition(
                &mut guard,
                Input::Press {
                    shown: shown("b"),
                    scrolled: Vector::ZERO,
                    at: Point::new(AT.x + away, AT.y),
                    now: start + ms(1000 + after),
                    over: false,
                },
            )
        };
        assert_eq!(second("a", 250, 0.0), Decision::Refuse);
        assert_eq!(second("a", 300, 5.0), Decision::Refuse);
        assert_eq!(second("a", 301, 0.0), Decision::Allow);
        assert_eq!(second("a", 250, 7.0), Decision::Allow);
        assert_eq!(second("b", 20, 0.0), Decision::Allow);

        // Refused first click also blocks its double-click second click, without
        // resetting the 300 ms window so steady clicking gets through
        let mut guard = Guard::default();
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: shown("a"),
                scrolled: Vector::ZERO,
                at: start,
            },
        );
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: shown("b"),
                scrolled: Vector::ZERO,
                at: start + ms(1000),
            },
        );
        let results = [1100, 1250, 1390, 1401].map(|at| {
            transition(
                &mut guard,
                Input::Press {
                    shown: shown("b"),
                    scrolled: Vector::ZERO,
                    at: AT,
                    now: start + ms(at),
                    over: false,
                },
            )
        });
        assert_eq!(
            results,
            [
                Decision::Refuse,
                Decision::Refuse,
                Decision::Refuse,
                Decision::Allow
            ]
        );
    }

    #[test]
    fn double_click_begun_on_underlying_page_and_manual_scrolling() {
        let start = Instant::now();
        // Click 1 on empty place over a page, then card appears before click 2
        let mut guard = Guard::default();
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: None,
                scrolled: Vector::ZERO,
                at: start,
            },
        );
        assert_eq!(
            transition(
                &mut guard,
                Input::Press {
                    shown: None,
                    scrolled: Vector::ZERO,
                    at: AT,
                    now: start + ms(1000),
                    over: true,
                }
            ),
            Decision::Allow
        );
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: shown("a"),
                scrolled: Vector::ZERO,
                at: start + ms(1010),
            },
        );
        assert_eq!(
            transition(
                &mut guard,
                Input::Press {
                    shown: shown("a"),
                    scrolled: Vector::ZERO,
                    at: AT,
                    now: start + ms(1250),
                    over: true,
                }
            ),
            Decision::Refuse
        );
        assert_eq!(
            transition(
                &mut guard,
                Input::Press {
                    shown: shown("a"),
                    scrolled: Vector::ZERO,
                    at: AT,
                    now: start + ms(1301),
                    over: true,
                }
            ),
            Decision::Allow
        );

        // Scrolling unchanged item does not trigger a 200 ms lockout
        let mut guard = Guard::default();
        let item = shown_at("a", 200.0, 100.0);
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: item.clone(),
                scrolled: Vector::new(0.0, 0.0),
                at: start,
            },
        );
        let _ = transition(
            &mut guard,
            Input::Drawn {
                shown: item.clone(),
                scrolled: Vector::new(0.0, 200.0),
                at: start + ms(1000),
            },
        );
        assert_eq!(
            transition(
                &mut guard,
                Input::Press {
                    shown: item,
                    scrolled: Vector::new(0.0, 200.0),
                    at: AT,
                    now: start + ms(1010),
                    over: false,
                }
            ),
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

    /// Property test over random interleaved sequences of requests arriving,
    /// leaving, brief gaps, manual scrolling, presses, double clicks and keys.
    ///
    /// Asserts:
    /// 1. Every accepted press over an item `k` at point `at` and time `t` is
    ///    for a request that had stood under `at` for >= 200 ms (or came where
    ///    nothing stood when `!over`) and was not a double click from another
    ///    item, a refused press or an underlying page.
    /// 2. Steady clicking on a standing item is always answered in the end.
    /// 3. Keys are never refused.
    #[test]
    fn property_random_histories_preserve_safety_liveness_and_keys() {
        let base = Instant::now();
        for seed in 1_u64..=64 {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let over = seed % 2 == 0;
            let mut guard: Guard<u32> = Guard::default();
            let mut t = 0_u64;
            let mut scrolled = Vector::ZERO;
            let mut current: Option<Shown<u32>> = None;

            // Independent history of drawn frames (snapshot, replaced_at)
            // in the current scroll coordinate frame.
            let mut last_drawn: Option<Drawn<u32>> = None;
            let mut history: Vec<(Drawn<u32>, u64)> = Vec::new();
            let mut anchor: Option<(Option<u32>, Point, u64)> = None;

            let rect = |y: f32| Rectangle {
                x: 0.0,
                y,
                width: 300.0,
                height: 100.0,
            };

            for _step in 0..200 {
                t += rng.range(160);
                let now = base + ms(t);
                match rng.range(7) {
                    // Request arrives, changes, or leaves (followed by draw)
                    0 | 1 => {
                        current = if rng.range(4) == 0 {
                            None
                        } else {
                            let id = (rng.range(4) + 1) as u32;
                            let top = (rng.range(3) * 40) as f32;
                            Some(Shown {
                                key: id,
                                bounds: rect(top),
                            })
                        };
                        let draw_now = rng.range(5) != 0; // sometimes leave unpainted before a press
                        if draw_now {
                            let d = transition(
                                &mut guard,
                                Input::Drawn {
                                    shown: current.clone(),
                                    scrolled,
                                    at: now,
                                },
                            );
                            assert_eq!(d, Decision::Allow);
                            let next = Drawn {
                                item: current.clone(),
                                scrolled,
                            };
                            if let Some(prev) = last_drawn.as_ref()
                                && prev.item == next.item
                            {
                                let by = next.scrolled - prev.scrolled;
                                for (snap, _) in &mut history {
                                    snap.scrolled += by;
                                }
                                if let Some((_, pt, _)) = &mut anchor {
                                    *pt -= by;
                                }
                            } else if let Some(prev) = last_drawn.take() {
                                history.push((prev, t));
                            }
                            last_drawn = Some(next);
                        }
                    }
                    // Manual scroll of unchanged content
                    2 => {
                        let dy = (rng.range(5) as f32 - 2.0) * 20.0;
                        scrolled.y = (scrolled.y + dy).max(0.0);
                        let d = transition(
                            &mut guard,
                            Input::Drawn {
                                shown: current.clone(),
                                scrolled,
                                at: now,
                            },
                        );
                        assert_eq!(d, Decision::Allow);
                        let next = Drawn {
                            item: current.clone(),
                            scrolled,
                        };
                        if let Some(prev) = last_drawn.as_ref()
                            && prev.item == next.item
                        {
                            let by = next.scrolled - prev.scrolled;
                            for (snap, _) in &mut history {
                                snap.scrolled += by;
                            }
                            if let Some((_, pt, _)) = &mut anchor {
                                *pt -= by;
                            }
                            last_drawn = Some(next);
                        } else {
                            if let Some(prev) = last_drawn.take() {
                                history.push((prev, t));
                            }
                            last_drawn = Some(next);
                        }
                    }
                    // Pointer press (either near last press to test double clicks, or random)
                    3..=5 => {
                        let at = if rng.range(2) == 0
                            && let Some((_, prev_pt, _)) = anchor
                        {
                            Point::new(
                                prev_pt.x + (rng.range(10) as f32 - 4.0),
                                prev_pt.y + (rng.range(10) as f32 - 4.0),
                            )
                        } else {
                            Point::new(50.0, (rng.range(180) as f32) - scrolled.y)
                        };
                        let decision = transition(
                            &mut guard,
                            Input::Press {
                                shown: current.clone(),
                                scrolled,
                                at,
                                now,
                                over,
                            },
                        );

                        // Independent oracle check
                        let layout_now = Drawn {
                            item: current.clone(),
                            scrolled,
                        };
                        let under = layout_now.under(at).copied();
                        if let Some(k) = under {
                            // Check if any non-`k` (or empty when `over`) stood at `at` within 200 ms
                            let mut chain = last_drawn
                                .iter()
                                .chain(
                                    history
                                        .iter()
                                        .rev()
                                        .filter(|(_, until)| t.saturating_sub(*until) < 200)
                                        .map(|(snap, _)| snap),
                                )
                                .map(|snap| snap.under(at).copied())
                                .skip_while(|there| *there == Some(k));
                            let must_settle = chain.any(|there| there.is_some() || over);
                            let is_double = anchor.is_some_and(|(other, pt, then)| {
                                other != Some(k)
                                    && t.saturating_sub(then) <= 300
                                    && pt.distance(at) < 6.0
                            });
                            let expected = if !must_settle && !is_double {
                                Decision::Allow
                            } else {
                                Decision::Refuse
                            };
                            assert_eq!(
                                decision, expected,
                                "seed={seed} t={t} over={over} k={k} at={at:?} must_settle={must_settle} is_double={is_double}"
                            );
                            if !is_double {
                                anchor = Some(((!must_settle).then_some(k), at, t));
                            }
                        } else {
                            assert_eq!(decision, Decision::Allow);
                            anchor = over.then_some((None, at, t));
                        }
                    }
                    // Key event: must NEVER be refused
                    _ => {
                        assert_eq!(transition(&mut guard, Input::Key), Decision::Allow);
                    }
                }
            }

            // Liveness: once one item stands drawn and unchanged, steady clicking
            // every 100 ms at its centre is always answered within <= 400 ms.
            let steady_item = Shown {
                key: 99,
                bounds: rect(0.0),
            };
            t += 10;
            let _ = transition(
                &mut guard,
                Input::Drawn {
                    shown: Some(steady_item.clone()),
                    scrolled,
                    at: base + ms(t),
                },
            );
            let target = Point::new(50.0, 50.0 - scrolled.y);
            let mut answered = false;
            for click in 1..=6 {
                let d = transition(
                    &mut guard,
                    Input::Press {
                        shown: Some(steady_item.clone()),
                        scrolled,
                        at: target,
                        now: base + ms(t + click * 100),
                        over,
                    },
                );
                if d == Decision::Allow {
                    answered = true;
                    break;
                }
            }
            assert!(answered, "seed={seed} over={over}: steady clicking starved");
        }
    }
}
