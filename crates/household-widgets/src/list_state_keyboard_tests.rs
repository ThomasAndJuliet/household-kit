// SPDX-License-Identifier: GPL-3.0-only

//! Property test of [`transition`] through the real [`Reader`] driver
//! functions (`reconcile_in_hand`, `step_candidate`, `settle_on_its_way`,
//! `focus_in_hand`, `mounted`, `take_deferred`): plays randomized sequences of
//! steps, activation keys, presses inside and outside rows, menus/dialogs
//! opened and returned, row additions/removals/filters, inline rename fields
//! closing, application `focus_in_hand` calls, empty-and-refill cycles, and
//! remounts, checking keyboard-ownership invariants after every event.

use super::*;
use crate::list_navigation::{Direction, ListStep};
use crate::list_state::blocks::Items;
use crate::list_state::place::{Boxes, Reader};
use std::rc::Rc;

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

    fn usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next() as usize) % bound
        }
    }

    fn bool(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

#[derive(Clone, Debug)]
struct Row {
    key: Name,
    shown: bool,
    built: bool,
    has_stop: bool,
    is_text_input: bool,
    control: Option<Id>,
}

/// World model driving a real [`Reader`] alongside toolkit focus state.
struct World {
    reader: Reader,
    items: Rc<Items>,
    rows: Vec<Row>,
    /// What widget inside the list's rows currently holds toolkit focus.
    focused_inside: Option<FocusedRow>,
    /// Whether something outside the list's rows currently holds toolkit focus.
    focused_outside: bool,
    /// Open menu/dialog borrowing focus, with the row key it would return to.
    lent_return: Option<Option<Name>>,
    next_id: u64,
}

impl World {
    fn new(rng: &mut Rng) -> Self {
        let mut w = Self {
            reader: Reader::default(),
            items: Rc::default(),
            rows: Vec::new(),
            focused_inside: None,
            focused_outside: rng.bool(),
            lent_return: None,
            next_id: 1,
        };
        let count = 1 + rng.usize(6);
        for _ in 0..count {
            let row = w.make_row(rng, true);
            w.rows.push(row);
        }
        w.reconcile();
        w.lay_out();
        w
    }

    fn make_row(&mut self, rng: &mut Rng, force_stop: bool) -> Row {
        let n = self.next_id;
        self.next_id += 1;
        let has_stop = force_stop || rng.usize(5) != 0;
        let is_text_input = has_stop && rng.usize(4) == 0;
        let control = has_stop.then(|| Id::new(format!("ctrl-{n}")));
        Row {
            key: Name::from(format!("r-{n}")),
            shown: true,
            built: rng.usize(3) != 0,
            has_stop,
            is_text_input,
            control,
        }
    }

    fn row(&self, key: &Name) -> Option<&Row> {
        self.rows.iter().find(|r| &r.key == key)
    }

    fn shown_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.shown.then_some(i))
            .collect()
    }

    fn build_boxes(&self) -> Rc<Boxes> {
        let mut boxes = Boxes::of(self.items.clone());
        boxes.column(0.0..100.0);
        boxes.group("wood".into(), 0.0..f32::MAX);
        let mut top = 0.0;
        let mut idx = 0;
        while idx < self.rows.len() {
            if self.rows[idx].built {
                if self.rows[idx].shown {
                    boxes.item(idx, top, 25.0);
                    top += 25.0;
                }
                idx += 1;
            } else {
                let start = idx;
                let mut shown = 0usize;
                while idx < self.rows.len() && !self.rows[idx].built {
                    if self.rows[idx].shown {
                        shown += 1;
                    }
                    idx += 1;
                }
                if shown > 0 {
                    let length = shown as f32 * 25.0;
                    boxes.left_out(start..idx, 0.0, top, length);
                    top += length;
                }
            }
        }
        Rc::new(boxes)
    }

    fn lay_out(&mut self) {
        let boxes = self.build_boxes();
        let _ = self.reader.laid_out(boxes, 100.0, 10_000.0);
    }

    fn carry_out(&mut self, effects: KeyboardEffects) {
        if effects.unfocus_rows {
            self.focused_inside = None;
        }
        if effects.claim_focus {
            self.focused_outside = false;
        }
        if effects.focus_in_hand {
            self.settle(false);
        }
    }

    fn flush_deferred(&mut self) {
        let deferred = self.reader.take_deferred();
        self.carry_out(deferred);
    }

    fn settle(&mut self, laid_out_anew: bool) {
        struct ModelTarget<'a> {
            rows: &'a [Row],
            focused_inside: &'a mut Option<FocusedRow>,
        }
        impl crate::list_state::SettleTarget for ModelTarget<'_> {
            fn focus_row(&mut self, key: &Name, target: &RowFocus) -> Option<bool> {
                let r = self.rows.iter().find(|r| &r.key == key)?;
                if !(r.shown && r.built) {
                    return None;
                }
                let ok = match target {
                    RowFocus::Row => r.has_stop,
                    RowFocus::Control(id) => r.has_stop && r.control.as_ref() == Some(id),
                };
                if ok {
                    *self.focused_inside = Some(FocusedRow {
                        row: r.key.clone(),
                        is_text_input: r.is_text_input,
                    });
                    Some(r.is_text_input)
                } else {
                    None
                }
            }

            fn built_has_stop(&mut self, key: &Name) -> bool {
                self.rows
                    .iter()
                    .find(|r| &r.key == key)
                    .is_some_and(|r| r.has_stop)
            }
        }
        let mut target = ModelTarget {
            rows: &self.rows,
            focused_inside: &mut self.focused_inside,
        };
        let effects = self
            .reader
            .settle_on_its_way(true, laid_out_anew, &mut target);
        self.carry_out(effects);
    }

    fn reconcile(&mut self) {
        let old = self.items.clone();
        let list = self.rows.iter().map(|r| (r.key.clone(), r.shown)).collect();
        let new = Rc::new(Items::for_test("wood", list));
        let _ = self.reader.reconcile_in_hand(&old, &new);
        self.items = new;
        // If the currently focused row disappeared or was hidden, the toolkit
        // drops its widget tree (and thus its focus).
        if let Some(f) = &self.focused_inside
            && !self
                .row(&f.row)
                .is_some_and(|r| r.shown && r.built && r.has_stop)
        {
            self.focused_inside = None;
        }
        self.lay_out();
        self.flush_deferred();
    }

    fn check_invariants(&self, step: usize, seed: u64, context: &str) {
        // 1. At most one thing has the keyboard (never both inside and outside rows).
        assert!(
            !(self.focused_inside.is_some() && self.focused_outside),
            "seed={seed} step={step} ({context}): both inside ({:?}) and outside focused! kb={:?} in_hand={:?}",
            self.focused_inside,
            self.reader.keyboard(),
            self.reader.in_hand()
        );
        // 2. Focus agrees with Keyboard state and row in hand.
        match self.reader.keyboard() {
            Keyboard::Elsewhere => {
                assert!(
                    self.focused_inside.is_none(),
                    "seed={seed} step={step} ({context}): Elsewhere but focused_inside={:?}",
                    self.focused_inside
                );
            }
            Keyboard::InHand { is_text_input } => {
                let f = self.focused_inside.as_ref().unwrap_or_else(|| {
                    panic!(
                        "seed={seed} step={step} ({context}): InHand but nothing focused! in_hand={:?}",
                        self.reader.in_hand()
                    )
                });
                assert_eq!(
                    self.reader.in_hand(),
                    Some(&f.row),
                    "seed={seed} step={step} ({context}): focused {:?} != in_hand {:?}",
                    f.row,
                    self.reader.in_hand()
                );
                assert_eq!(
                    f.is_text_input, *is_text_input,
                    "seed={seed} step={step} ({context}): text_input mismatch"
                );
            }
            Keyboard::Lent { .. } => {
                assert!(
                    self.focused_inside.is_none(),
                    "seed={seed} step={step} ({context}): Lent but focused_inside={:?}",
                    self.focused_inside
                );
            }
            Keyboard::OnItsWay(_) => {
                assert!(
                    self.focused_inside.is_none(),
                    "seed={seed} step={step} ({context}): OnItsWay but focused_inside={:?}",
                    self.focused_inside
                );
            }
        }
    }
}

#[test]
fn property_transition_preserves_single_keyboard_owner_and_never_steals_from_outside() {
    let steps = [
        ListStep::Direction(Direction::Previous),
        ListStep::Direction(Direction::Next),
        ListStep::Direction(Direction::First),
        ListStep::Direction(Direction::Last),
        ListStep::PageUp,
        ListStep::PageDown,
    ];
    for seed in 1..=200u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut world = World::new(&mut rng);
        world.check_invariants(0, seed, "init");

        for step in 1..=150 {
            let outside_owned_before =
                world.focused_outside && *world.reader.keyboard() == Keyboard::Elsewhere;
            let mut legit_take_from_outside = false;
            let action = rng.usize(15);
            let label;

            match action {
                // Navigation step using the real Reader::step_candidate.
                0 | 1 => {
                    label = "step";
                    let list_step = steps[rng.usize(steps.len())];
                    let cand = world
                        .reader
                        .step_candidate(list_step, |k| world.row(k).is_some_and(|r| r.has_stop));
                    let effects = world.reader.apply_keyboard(KeyboardInput::Step(cand));
                    world.carry_out(effects);
                }
                // Activation key (Enter / Space).
                2 => {
                    label = "activation";
                    let was_on_way = matches!(world.reader.keyboard(), Keyboard::OnItsWay(_));
                    let effects = world.reader.apply_keyboard(KeyboardInput::ActivationKey);
                    if was_on_way {
                        assert!(
                            effects.capture_event,
                            "seed={seed} step={step}: Enter/Space must be swallowed while OnItsWay"
                        );
                    }
                    world.carry_out(effects);
                }
                // Press on a shown row (button click or text-input click).
                3 => {
                    label = "press_in_row";
                    let shown = world.shown_indices();
                    if !shown.is_empty() {
                        let r = world.rows[shown[rng.usize(shown.len())]].clone();
                        let focuses_entry = r.built && r.has_stop && r.is_text_input && rng.bool();
                        let focused_in_pressed = if focuses_entry {
                            legit_take_from_outside = true;
                            world.focused_outside = false;
                            let f = FocusedRow {
                                row: r.key.clone(),
                                is_text_input: true,
                            };
                            world.focused_inside = Some(f.clone());
                            Some(f)
                        } else {
                            world.focused_outside = false;
                            world.focused_inside = None;
                            None
                        };
                        world.lent_return = None;
                        let effects = world.reader.apply_keyboard(KeyboardInput::PressInRow {
                            key: r.key,
                            focused_in_pressed,
                        });
                        world.carry_out(effects);
                    }
                }
                // Press outside the rows (outside list, heading, or page).
                4 => {
                    label = "press_outside";
                    world.focused_inside = None;
                    world.focused_outside = rng.bool();
                    world.lent_return = None;
                    let effects = world.reader.apply_keyboard(KeyboardInput::PressOutside);
                    world.carry_out(effects);
                }
                // Focus operation: Tab into row in hand, or Tab/focus outside rows.
                5 => {
                    label = "focus_op";
                    world.lent_return = None;
                    let into_list = rng.bool();
                    let target = if into_list {
                        world
                            .reader
                            .in_hand()
                            .cloned()
                            .and_then(|k| world.row(&k).cloned())
                            .filter(|r| r.shown && r.built && r.has_stop)
                    } else {
                        None
                    };
                    if let Some(r) = target {
                        legit_take_from_outside = true;
                        world.focused_outside = false;
                        let f = FocusedRow {
                            row: r.key,
                            is_text_input: r.is_text_input,
                        };
                        world.focused_inside = Some(f.clone());
                        let effects = world
                            .reader
                            .apply_keyboard(KeyboardInput::FocusOperation(Some(f)));
                        world.carry_out(effects);
                    } else {
                        world.focused_inside = None;
                        world.focused_outside = true;
                        let effects = world
                            .reader
                            .apply_keyboard(KeyboardInput::FocusOperation(None));
                        world.carry_out(effects);
                    }
                }
                // Menu or dialog opens (`FocusLent`) or closes (`FocusReturned`).
                6 => {
                    label = "menu_loan";
                    if world.lent_return.is_none() {
                        let saved = world.focused_inside.as_ref().map(|f| f.row.clone());
                        world.focused_inside = None;
                        world.focused_outside = false;
                        world.lent_return = Some(saved);
                        let effects = world.reader.apply_keyboard(KeyboardInput::FocusLent);
                        world.carry_out(effects);
                    } else {
                        let saved = world.lent_return.take().flatten();
                        let returned = saved
                            .and_then(|k| world.row(&k).cloned())
                            .filter(|r| r.shown && r.built && r.has_stop)
                            .map(|r| FocusedRow {
                                row: r.key,
                                is_text_input: r.is_text_input,
                            });
                        world.focused_inside = returned.clone();
                        let effects = world
                            .reader
                            .apply_keyboard(KeyboardInput::FocusReturned(returned));
                        world.carry_out(effects);
                    }
                }
                // Add a row (at front, middle or end).
                7 => {
                    label = "add_row";
                    let new_row = world.make_row(&mut rng, false);
                    let pos = rng.usize(world.rows.len() + 1);
                    world.rows.insert(pos, new_row);
                    world.reconcile();
                }
                // Remove a row (often the row in hand).
                8 => {
                    label = "remove_row";
                    if !world.rows.is_empty() {
                        let idx = if rng.bool() {
                            world
                                .reader
                                .in_hand()
                                .and_then(|k| world.rows.iter().position(|r| &r.key == k))
                                .unwrap_or_else(|| rng.usize(world.rows.len()))
                        } else {
                            rng.usize(world.rows.len())
                        };
                        world.rows.remove(idx);
                        world.reconcile();
                    }
                }
                // Filter / hide / unhide rows, or empty and refill the whole list.
                9 => {
                    label = "filter_or_empty";
                    if rng.usize(3) == 0 {
                        let hide_all = world.rows.iter().any(|r| r.shown);
                        for r in &mut world.rows {
                            r.shown = !hide_all;
                        }
                    } else if !world.rows.is_empty() {
                        let idx = rng.usize(world.rows.len());
                        world.rows[idx].shown = !world.rows[idx].shown;
                    }
                    world.reconcile();
                }
                // Rename field inside row in hand closes (becomes ordinary row, drops focus).
                10 => {
                    label = "rename_close";
                    if let Some(f) = &world.focused_inside
                        && let Some(r) = world.rows.iter_mut().find(|r| r.key == f.row)
                    {
                        r.is_text_input = false;
                        world.focused_inside = None;
                        let effects = world.reader.apply_keyboard(KeyboardInput::Observe(None));
                        world.carry_out(effects);
                    }
                }
                // Application calls `focus_in_hand` (may happen during an open loan!).
                11 => {
                    label = "app_focus";
                    legit_take_from_outside = true;
                    let (key, target) = if rng.usize(4) == 0 {
                        // Key not yet in list (tests deferred unfocus_rows!).
                        (Name::from("later"), RowFocus::Row)
                    } else if rng.bool() || world.rows.is_empty() {
                        let mut new_row = world.make_row(&mut rng, true);
                        new_row.built = rng.bool();
                        let key = new_row.key.clone();
                        let target = if rng.bool()
                            && let Some(id) = new_row.control.clone()
                        {
                            RowFocus::Control(id)
                        } else {
                            RowFocus::Row
                        };
                        world.rows.push(new_row);
                        (key, target)
                    } else {
                        let idx = rng.usize(world.rows.len());
                        let r = &world.rows[idx];
                        let target = if rng.bool()
                            && let Some(id) = r.control.clone()
                        {
                            RowFocus::Control(id)
                        } else {
                            RowFocus::Row
                        };
                        (r.key.clone(), target)
                    };
                    world.reader.focus_in_hand(key, target);
                    world.reconcile();
                }
                // List widget unmounts and remounts with no earlier layout.
                12 => {
                    label = "remount";
                    world.focused_inside = None;
                    world.lent_return = None;
                    world.reader.mounted();
                    world.flush_deferred();
                }
                // Layout / view build arrives: build `in_hand` (usually) and settle.
                _ => {
                    label = "layout_settle";
                    if let Some(k) = world.reader.in_hand().cloned()
                        && let Some(r) = world.rows.iter_mut().find(|r| r.key == k)
                        && rng.usize(4) != 0
                    {
                        r.built = true;
                    }
                    world.lay_out();
                    world.flush_deferred();
                    if matches!(world.reader.keyboard(), Keyboard::OnItsWay(_)) {
                        world.settle(true);
                    } else {
                        let effects = world
                            .reader
                            .apply_keyboard(KeyboardInput::Observe(world.focused_inside.clone()));
                        world.carry_out(effects);
                    }
                }
            }

            // Never taken from outside without Tab / row-entry press / focus_in_hand.
            if outside_owned_before
                && !legit_take_from_outside
                && label != "press_outside"
                && label != "menu_loan"
                && label != "focus_op"
                && label != "press_in_row"
            {
                assert!(
                    world.focused_outside && *world.reader.keyboard() == Keyboard::Elsewhere,
                    "seed={seed} step={step} ({label}): stole keyboard from outside! kb={:?}",
                    world.reader.keyboard()
                );
            }
            world.check_invariants(step, seed, label);
        }
    }
}
