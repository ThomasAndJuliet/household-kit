// SPDX-License-Identifier: GPL-3.0-only

//! Keyboard ownership for a `.one_stop()` list: one enum ([`Keyboard`]) and one
//! pure transition function ([`transition`]) with no widget, clock or window.
//!
//! Every pair of state and event is matched explicitly (no catch-all arm over
//! the states), so the compiler checks that adding a state or an event updates
//! every transition.

use crate::said::Name;
use cosmic::widget::Id;

/// Which stop inside a row takes the keyboard when an application puts that row
/// in hand ([`ListState::focus_in_hand`](crate::view::ListState::focus_in_hand)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowFocus {
    /// The row's own primary stop.
    Row,
    /// A control inside the row named by its widget id (for example a
    /// [`TextEntry::id`](crate::view::TextEntry::id) for an inline rename).
    Control(Id),
}

/// How many layouts [`Keyboard::OnItsWay`] waits for a non-empty row in hand to
/// be built or to yield a focusable stop before giving up.
pub(crate) const MAX_HANDOFF_WAITS: u8 = 3;

/// Direction in which a step walks when skipping rows without a stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepDirection {
    Forward,
    Backward,
}

/// Direction and origin carried while a step waits for an unbuilt row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StepCarry {
    pub(crate) direction: StepDirection,
    /// The row where the step began, restored if no row in `direction` has a stop.
    pub(crate) origin: Option<Name>,
}

/// What [`Keyboard::OnItsWay`] is waiting to focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    /// The row's own stop or a named control inside it.
    pub(crate) target: RowFocus,
    /// Carried across an unbuilt row during a keyboard step so a row with no
    /// stop continues in the same direction.
    pub(crate) step: Option<StepCarry>,
    /// Requested by [`ListState::focus_in_hand`](crate::view::ListState::focus_in_hand)
    /// for a specific key; if that key is not shown in the list at all, the
    /// list does not steal focus onto an unrelated row, and the request survives
    /// a fresh mount of the list widget.
    pub(crate) from_app: bool,
    /// Layouts spent waiting for a non-empty target. Never incremented while
    /// the list is empty.
    pub(crate) waits: u8,
}

impl Pending {
    pub(crate) fn row() -> Self {
        Self {
            target: RowFocus::Row,
            step: None,
            from_app: false,
            waits: 0,
        }
    }
}

/// Who holds the keyboard in a `.one_stop()` list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Keyboard {
    /// Nothing in the list's rows has it. The list never takes it from here
    /// except by a focus operation landing in a row, a press on a row that
    /// focuses a control inside it, or [`ListState::focus_in_hand`](crate::view::ListState::focus_in_hand).
    #[default]
    Elsewhere,
    /// The row in hand has it: its own stop, a control in it, or a text entry.
    InHand { is_text_input: bool },
    /// A menu or dialog opened from the list has it on loan and will give it
    /// back. If the application called [`ListState::focus_in_hand`](crate::view::ListState::focus_in_hand)
    /// during the loan (or the loan began while `OnItsWay`), `then` remembers
    /// the pending target without disturbing the open menu or dialog.
    Lent { then: Option<Pending> },
    /// The row in hand is to get it, and is not built, not laid out, or not
    /// present yet (including while the list is empty).
    OnItsWay(Pending),
}

/// A one-stop list's keyboard state: the row in hand (by key) and who has the
/// keyboard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct OneStop {
    pub(crate) in_hand: Option<Name>,
    pub(crate) keyboard: Keyboard,
}

/// What currently holds toolkit focus inside a built row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FocusedRow {
    pub(crate) row: Name,
    pub(crate) is_text_input: bool,
}

/// What stepping over the list's items found in the requested direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StepCandidate {
    /// A built row that has a focusable stop.
    BuiltWithStop(Name),
    /// A row that is not built yet; whether it has a stop is known once built.
    Unbuilt { key: Name, direction: StepDirection },
    /// No row in that direction has a stop (or the list is empty).
    NoneInDirection,
}

/// Progress of [`Keyboard::OnItsWay`] when settled on a layout or frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WayFact {
    /// The list has no shown rows (`in_hand` is `None`).
    Empty,
    /// `in_hand` is not built in the last layout.
    NotBuilt {
        leaves_out: bool,
        laid_out_anew: bool,
    },
    /// `in_hand` is built and focusing `pending.target` succeeded.
    Landed { is_text_input: bool },
    /// `in_hand` is built and had no matching stop.
    NoStop {
        next: StepCandidate,
        origin_shown: bool,
        laid_out_anew: bool,
    },
}

/// Every event that can change [`OneStop`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KeyboardInput {
    /// A list widget with no earlier layout was just mounted (first layout of
    /// a new widget tree, e.g. after navigating back to the page).
    Mounted,
    /// A navigation key (Up, Down, Home, End, PageUp, PageDown) was pressed.
    Step(StepCandidate),
    /// Enter or Space was pressed (checked before row widgets hear it).
    ActivationKey,
    /// A pointer pressed on row `key`; `focused_in_pressed` is set only if a
    /// control inside `key` itself holds focus after the press ran.
    PressInRow {
        key: Name,
        focused_in_pressed: Option<FocusedRow>,
    },
    /// A pointer pressed outside the list's rows (outside the list, in a
    /// heading, or in page content around the columns).
    PressOutside,
    /// A focus-moving operation (`Tab`, `Shift+Tab`, `focus`, `unfocus`) ran
    /// across the window and left `focused` inside the list's rows.
    FocusOperation(Option<FocusedRow>),
    /// A menu or dialog over the list borrowed the keyboard (`FocusEffect::Lends`).
    FocusLent,
    /// A menu or dialog closed and returned focus (`FocusEffect::GivesBack`).
    FocusReturned(Option<FocusedRow>),
    /// The application called [`ListState::focus_in_hand`](crate::view::ListState::focus_in_hand).
    AppFocus { key: Name, target: RowFocus },
    /// `reconcile_in_hand` ran against a new view's items.
    Reconciled {
        next_in_hand: Option<Name>,
        /// Whether the old `in_hand` existed in the previous items.
        old_was_known: bool,
    },
    /// Post-event observation of which row currently holds focus (when not
    /// settling `OnItsWay`).
    Observe(Option<FocusedRow>),
    /// Settlement step for [`Keyboard::OnItsWay`].
    Settle(WayFact),
}

/// What the caller must carry out in order after [`transition`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub(crate) struct KeyboardEffects {
    /// Capture the current key event so nothing else acts on it.
    pub(crate) capture_event: bool,
    /// Unfocus every focusable stop inside the list's rows (never headings or
    /// page controls outside rows).
    pub(crate) unfocus_rows: bool,
    /// Focus `in_hand` now (caller settles the result via `Settle`).
    pub(crate) focus_in_hand: bool,
    /// Tell the window host that this list's rows now own focus, clearing any
    /// focus outside those rows and notifying other lists.
    pub(crate) claim_focus: bool,
    /// Queue a reveal jump (`Reveal::Nearest`) for `in_hand`.
    pub(crate) reveal_in_hand: bool,
    /// Request a new view so unbuilt rows are built.
    pub(crate) need_view: bool,
}

impl KeyboardEffects {
    /// Combine `other` into `self` so deferred effects are never lost.
    pub(crate) fn merge(&mut self, other: Self) {
        self.capture_event |= other.capture_event;
        self.unfocus_rows |= other.unfocus_rows;
        self.focus_in_hand |= other.focus_in_hand;
        self.claim_focus |= other.claim_focus;
        self.reveal_in_hand |= other.reveal_in_hand;
        self.need_view |= other.need_view;
    }
}

/// Decide the next [`OneStop`] state and [`KeyboardEffects`] for `input`.
///
/// Matches every `(Keyboard, KeyboardInput)` pair explicitly with no catch-all
/// arm over the states.
pub(crate) fn transition(state: &mut OneStop, input: KeyboardInput) -> KeyboardEffects {
    let mut effects = KeyboardEffects::default();
    let keyboard = std::mem::replace(&mut state.keyboard, Keyboard::Elsewhere);
    state.keyboard = match input {
        KeyboardInput::Mounted => match keyboard {
            Keyboard::Elsewhere | Keyboard::InHand { .. } | Keyboard::Lent { .. } => {
                Keyboard::Elsewhere
            }
            Keyboard::OnItsWay(pending) if pending.from_app => Keyboard::OnItsWay(pending),
            Keyboard::OnItsWay(_) => Keyboard::Elsewhere,
        },

        KeyboardInput::Step(candidate) => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::Lent { then } => Keyboard::Lent { then },
            Keyboard::InHand {
                is_text_input: true,
            } => Keyboard::InHand {
                is_text_input: true,
            },
            Keyboard::InHand {
                is_text_input: false,
            } => apply_step(state, candidate, None, &mut effects),
            Keyboard::OnItsWay(pending) => {
                if state.in_hand.is_none() {
                    Keyboard::OnItsWay(pending)
                } else {
                    apply_step(state, candidate, Some(pending), &mut effects)
                }
            }
        },

        KeyboardInput::ActivationKey => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::InHand { is_text_input } => Keyboard::InHand { is_text_input },
            Keyboard::Lent { then } => Keyboard::Lent { then },
            Keyboard::OnItsWay(pending) => {
                // While on its way, Enter and Space act on no row; the list
                // swallows them and does not store them.
                effects.capture_event = true;
                Keyboard::OnItsWay(pending)
            }
        },

        KeyboardInput::PressInRow {
            key,
            focused_in_pressed,
        } => {
            state.in_hand = Some(key);
            if let Some(f) = focused_in_pressed {
                state.in_hand = Some(f.row);
                Keyboard::InHand {
                    is_text_input: f.is_text_input,
                }
            } else {
                match keyboard {
                    Keyboard::Elsewhere => Keyboard::Elsewhere,
                    Keyboard::InHand { .. } | Keyboard::Lent { .. } | Keyboard::OnItsWay(_) => {
                        effects.unfocus_rows = true;
                        Keyboard::Elsewhere
                    }
                }
            }
        }

        KeyboardInput::PressOutside => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::InHand { .. } | Keyboard::Lent { .. } | Keyboard::OnItsWay(_) => {
                effects.unfocus_rows = true;
                Keyboard::Elsewhere
            }
        },

        KeyboardInput::FocusOperation(focused) => {
            if let Some(f) = focused {
                state.in_hand = Some(f.row);
                Keyboard::InHand {
                    is_text_input: f.is_text_input,
                }
            } else {
                match keyboard {
                    Keyboard::Elsewhere => Keyboard::Elsewhere,
                    Keyboard::InHand { .. } | Keyboard::Lent { .. } | Keyboard::OnItsWay(_) => {
                        effects.unfocus_rows = true;
                        Keyboard::Elsewhere
                    }
                }
            }
        }

        KeyboardInput::FocusLent => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::InHand { .. } => Keyboard::Lent { then: None },
            Keyboard::Lent { then } => Keyboard::Lent { then },
            Keyboard::OnItsWay(pending) => Keyboard::Lent {
                then: Some(pending),
            },
        },

        KeyboardInput::FocusReturned(focused) => match (keyboard, focused) {
            (
                Keyboard::Lent {
                    then: Some(pending),
                },
                focused,
            ) => {
                effects.unfocus_rows = focused.is_some();
                effects.focus_in_hand = state.in_hand.is_some();
                Keyboard::OnItsWay(pending)
            }
            (Keyboard::OnItsWay(pending), focused) => {
                effects.unfocus_rows = focused.is_some();
                Keyboard::OnItsWay(pending)
            }
            (
                Keyboard::Elsewhere | Keyboard::InHand { .. } | Keyboard::Lent { then: None },
                Some(f),
            ) => {
                state.in_hand = Some(f.row);
                Keyboard::InHand {
                    is_text_input: f.is_text_input,
                }
            }
            (Keyboard::Elsewhere, None) => Keyboard::Elsewhere,
            (Keyboard::InHand { .. } | Keyboard::Lent { then: None }, None) => {
                effects.focus_in_hand = state.in_hand.is_some();
                Keyboard::OnItsWay(Pending::row())
            }
        },

        KeyboardInput::AppFocus { key, target } => {
            state.in_hand = Some(key);
            effects.reveal_in_hand = true;
            let pending = Pending {
                target,
                step: None,
                from_app: true,
                waits: 0,
            };
            match keyboard {
                Keyboard::Elsewhere => Keyboard::OnItsWay(pending),
                Keyboard::InHand { .. } | Keyboard::OnItsWay(_) => {
                    effects.unfocus_rows = true;
                    Keyboard::OnItsWay(pending)
                }
                Keyboard::Lent { .. } => Keyboard::Lent {
                    then: Some(pending),
                },
            }
        }

        KeyboardInput::Reconciled {
            next_in_hand,
            old_was_known,
        } => {
            let changed = next_in_hand != state.in_hand;
            state.in_hand = next_in_hand;
            match keyboard {
                Keyboard::Elsewhere => Keyboard::Elsewhere,
                Keyboard::InHand { is_text_input } => {
                    if changed {
                        effects.unfocus_rows = true;
                        Keyboard::OnItsWay(Pending::row())
                    } else {
                        Keyboard::InHand { is_text_input }
                    }
                }
                Keyboard::Lent { then } => {
                    let then = match then {
                        Some(pending) if !changed => Some(pending),
                        Some(pending) if pending.from_app && !old_was_known => None,
                        Some(_) => Some(Pending::row()),
                        None => None,
                    };
                    Keyboard::Lent { then }
                }
                Keyboard::OnItsWay(pending) => {
                    if !changed {
                        Keyboard::OnItsWay(pending)
                    } else if pending.from_app && !old_was_known {
                        // The application named a key that was neither in the
                        // old list nor in the new list: do not steal focus.
                        Keyboard::Elsewhere
                    } else {
                        Keyboard::OnItsWay(Pending::row())
                    }
                }
            }
        }

        KeyboardInput::Observe(focused) => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::Lent { then } => Keyboard::Lent { then },
            Keyboard::OnItsWay(pending) => Keyboard::OnItsWay(pending),
            Keyboard::InHand { .. } => match focused {
                Some(f) => {
                    state.in_hand = Some(f.row);
                    Keyboard::InHand {
                        is_text_input: f.is_text_input,
                    }
                }
                None => {
                    effects.focus_in_hand = state.in_hand.is_some();
                    Keyboard::OnItsWay(Pending::row())
                }
            },
        },

        KeyboardInput::Settle(way) => match keyboard {
            Keyboard::Elsewhere => Keyboard::Elsewhere,
            Keyboard::InHand { is_text_input } => Keyboard::InHand { is_text_input },
            Keyboard::Lent { then } => Keyboard::Lent { then },
            Keyboard::OnItsWay(pending) => settle_way(state, pending, way, &mut effects),
        },
    };
    effects
}

fn apply_step(
    state: &mut OneStop,
    candidate: StepCandidate,
    existing: Option<Pending>,
    effects: &mut KeyboardEffects,
) -> Keyboard {
    match candidate {
        StepCandidate::BuiltWithStop(key) => {
            state.in_hand = Some(key);
            effects.capture_event = true;
            effects.focus_in_hand = true;
            effects.reveal_in_hand = true;
            Keyboard::OnItsWay(Pending::row())
        }
        StepCandidate::Unbuilt { key, direction } => {
            let origin = existing
                .as_ref()
                .and_then(|p| p.step.as_ref().and_then(|s| s.origin.clone()))
                .or_else(|| state.in_hand.clone());
            state.in_hand = Some(key);
            effects.capture_event = true;
            effects.unfocus_rows = true;
            effects.reveal_in_hand = true;
            effects.need_view = true;
            Keyboard::OnItsWay(Pending {
                target: RowFocus::Row,
                step: Some(StepCarry { direction, origin }),
                from_app: false,
                waits: 0,
            })
        }
        StepCandidate::NoneInDirection => {
            if state.in_hand.is_some() {
                effects.capture_event = true;
                effects.reveal_in_hand = true;
            }
            match existing {
                Some(pending) => Keyboard::OnItsWay(pending),
                None => Keyboard::InHand {
                    is_text_input: false,
                },
            }
        }
    }
}

fn settle_way(
    state: &mut OneStop,
    mut pending: Pending,
    way: WayFact,
    effects: &mut KeyboardEffects,
) -> Keyboard {
    match way {
        WayFact::Empty => Keyboard::OnItsWay(pending),
        WayFact::Landed { is_text_input } => {
            effects.claim_focus = true;
            Keyboard::InHand { is_text_input }
        }
        WayFact::NotBuilt {
            leaves_out,
            laid_out_anew,
        } => {
            if !laid_out_anew {
                effects.need_view = leaves_out;
                Keyboard::OnItsWay(pending)
            } else if leaves_out && pending.waits < MAX_HANDOFF_WAITS {
                pending.waits = pending.waits.saturating_add(1);
                effects.need_view = true;
                Keyboard::OnItsWay(pending)
            } else {
                effects.unfocus_rows = true;
                Keyboard::Elsewhere
            }
        }
        WayFact::NoStop {
            next,
            origin_shown,
            laid_out_anew,
        } => match pending.target {
            RowFocus::Control(_) => {
                if !laid_out_anew {
                    Keyboard::OnItsWay(pending)
                } else if pending.waits < MAX_HANDOFF_WAITS {
                    pending.waits = pending.waits.saturating_add(1);
                    Keyboard::OnItsWay(pending)
                } else {
                    effects.unfocus_rows = true;
                    Keyboard::Elsewhere
                }
            }
            RowFocus::Row => match pending.step {
                Some(carry) => match next {
                    StepCandidate::BuiltWithStop(key) => {
                        state.in_hand = Some(key);
                        effects.focus_in_hand = true;
                        effects.reveal_in_hand = true;
                        Keyboard::OnItsWay(Pending::row())
                    }
                    StepCandidate::Unbuilt { key, direction }
                        if pending.waits < MAX_HANDOFF_WAITS =>
                    {
                        state.in_hand = Some(key);
                        effects.reveal_in_hand = true;
                        effects.need_view = true;
                        Keyboard::OnItsWay(Pending {
                            target: RowFocus::Row,
                            step: Some(StepCarry {
                                direction,
                                origin: carry.origin,
                            }),
                            from_app: false,
                            waits: pending.waits.saturating_add(1),
                        })
                    }
                    StepCandidate::Unbuilt { .. } | StepCandidate::NoneInDirection => {
                        if origin_shown && let Some(origin) = carry.origin {
                            state.in_hand = Some(origin);
                            effects.focus_in_hand = true;
                            effects.reveal_in_hand = true;
                            Keyboard::OnItsWay(Pending::row())
                        } else {
                            effects.unfocus_rows = true;
                            Keyboard::Elsewhere
                        }
                    }
                },
                None => match next {
                    StepCandidate::BuiltWithStop(key) if !pending.from_app => {
                        state.in_hand = Some(key);
                        effects.focus_in_hand = true;
                        effects.reveal_in_hand = true;
                        Keyboard::OnItsWay(Pending::row())
                    }
                    StepCandidate::Unbuilt { key, direction }
                        if !pending.from_app && pending.waits < MAX_HANDOFF_WAITS =>
                    {
                        state.in_hand = Some(key);
                        effects.reveal_in_hand = true;
                        effects.need_view = true;
                        Keyboard::OnItsWay(Pending {
                            target: RowFocus::Row,
                            step: Some(StepCarry {
                                direction,
                                origin: None,
                            }),
                            from_app: false,
                            waits: pending.waits.saturating_add(1),
                        })
                    }
                    _ => {
                        effects.unfocus_rows = true;
                        Keyboard::Elsewhere
                    }
                },
            },
        },
    }
}

#[cfg(test)]
#[path = "list_state_keyboard_tests.rs"]
mod tests;
