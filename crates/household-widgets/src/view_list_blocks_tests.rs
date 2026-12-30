// SPDX-License-Identifier: GPL-3.0-only

//! The blocks by themselves: a vector that is edited, compared again and again, says
//! the same as one that was never seen before.

use super::*;
use std::cell::RefCell;
use std::hint::black_box;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct Tree {
    name: Rc<str>,
    age: u32,
}

/// Which trees are shown: those at least this old.
type Least = u32;

fn tree(at: u32, age: u32) -> Tree {
    Tree {
        name: format!("tree-{at}").into(),
        age,
    }
}

thread_local! {
    /// How many keys were asked for, and how many times whether a tree is shown.
    static ASKED: RefCell<(usize, usize)> = const { RefCell::new((0, 0)) };
}

fn rows<'a>(trees: &'a Vector<Tree>, least: &'a Least) -> Rows<'a, Tree, String, Least> {
    let key = |tree: &Tree| {
        ASKED.with_borrow_mut(|(keys, _)| *keys += 1);
        tree.name.to_string()
    };
    Rows::of(trees, key).shown_by(least, |least, tree| {
        ASKED.with_borrow_mut(|(_, shown)| *shown += 1);
        tree.age >= *least
    })
}

/// What a list keeps of one group from view to view.
#[derive(Default)]
struct List {
    kept: Option<KeptOf>,
    items: Items,
}

impl List {
    /// A view with these trees. How many keys and filters it asked for.
    fn view(&mut self, trees: &Vector<Tree>, least: Least) -> (usize, usize) {
        ASKED.set((0, 0));
        let (blocks, kept) = rows(trees, &least).compare(self.kept.take());
        self.kept = Some(kept);
        self.items = Items::after(&self.items, vec![("wood".into(), blocks)]);
        ASKED.take()
    }

    /// The same view, by a list that never saw another.
    fn anew(trees: &Vector<Tree>, least: Least) -> Items {
        let mut list = Self::default();
        list.view(trees, least);
        list.items
    }
}

/// `items` says of `trees` what is true, with the lengths `known`.
fn assert_says(items: &Items, trees: &Vector<Tree>, least: Least, known: &HashMap<String, f32>) {
    assert_eq!(items.len(), trees.len());
    let mut first = HashMap::new();
    let mut twice = HashSet::new();
    let mut lengths = Vec::new();
    for (at, tree) in trees.iter().enumerate() {
        let name = Name::from(tree.name.to_string());
        assert_eq!(items.key(at), Some(&name));
        assert_eq!(items.is_shown(at), tree.age >= least, "{name:?}");
        if first.contains_key(&name) {
            twice.insert(name.clone());
        }
        first.entry(name).or_insert(at);
        lengths.push(known.get(&*tree.name).copied());
    }
    assert_eq!(items.spots.len(), first.len(), "no key of one that is gone");
    for (name, at) in &first {
        assert_eq!(items.number(name), Some(*at), "{name:?}");
        assert!(items.has(name));
    }
    let given: HashSet<_> = items.given_twice().iter().cloned().collect();
    assert_eq!((items.given_twice().len(), &given), (twice.len(), &twice));

    let there: Vec<_> = lengths.iter().flatten().map(|by| f64::from(*by)).collect();
    let mean = there.iter().sum::<f64>() / to_f64(there.len());
    let likely = if there.is_empty() { 40.0 } else { mean };
    // The lengths, and what runs of all shapes come to, a gap of 3 between two trees.
    let length = |at: usize| match (trees[at].age >= least, lengths[at]) {
        (false, _) => 0.0,
        (true, None) => likely,
        (true, Some(length)) => f64::from(length),
    };
    let close = |one: f32, other: f64| (f64::from(one) - other).abs() <= 1e-2;
    let count = trees.len();
    for run in [
        0..count,
        0..count / 2,
        count / 3..count,
        count / 4..count * 3 / 4,
        count.min(1)..count.min(2),
    ] {
        let shown: Vec<_> = run.clone().filter(|at| items.is_shown(*at)).collect();
        assert_eq!(items.first_shown(run.clone()), shown.first().copied());
        assert_eq!(items.last_shown(run.clone()), shown.last().copied());
        let found = items.length_of(run.clone(), 3.0);
        assert_eq!(found.shown, shown.len());
        let mut top = 0.0;
        for at in &shown {
            assert!(close(items.length(*at), length(*at)));
            // In the middle of it, and in the gap before it.
            for down in [top + length(*at) / 2.0, top - 1.5] {
                assert_eq!(items.number_at(run.clone(), 3.0, to_f32(down)), Some(*at));
            }
            top += length(*at) + 3.0;
        }
        let far = items.number_at(run.clone(), 3.0, f32::INFINITY);
        assert_eq!(far, shown.last().copied());
        assert!(
            close(found.length, (top - 3.0).max(0.0)),
            "{found:?}, {top}"
        );
    }
}

/// Numbers that look like chance and are the same every time.
fn numbers(seed: u32) -> impl FnMut(usize) -> usize {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    move |below| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize % below.max(1)
    }
}

/// Change `trees` in one of all the ways there are.
fn edit(trees: &mut Vector<Tree>, new: &mut u32, chance: &mut impl FnMut(usize) -> usize) {
    *new += 1;
    let (count, at) = (trees.len(), chance(trees.len()));
    let mut some = |count: usize| -> Vector<Tree> {
        (0..count)
            .map(|_| {
                *new += 1;
                tree(*new, *new % 5)
            })
            .collect()
    };
    match chance(16) {
        0 | 1 => trees.append(some(1)),
        2 => trees.push_front(some(1).remove(0)),
        3 if count > 0 => trees.insert(at, some(1).remove(0)),
        4 if count > 0 => drop(trees.remove(at)),
        // One item changes and its key does not, by itself or in whether it is shown.
        5 | 6 if count > 0 => trees[at].age += 1,
        // One of another key takes its place.
        7 if count > 0 => trees[at] = some(1).remove(0),
        // One moves to the top.
        8 if count > 0 => {
            let one = trees.remove(at);
            trees.push_front(one);
        }
        9 => trees.append(some(100)),
        10 => trees.truncate(at),
        11 => *trees = trees.skip(at / 4),
        12 => trees.sort_by(|a, b| (a.age, &a.name).cmp(&(b.age, &b.name))),
        // The same in a vector made anew.
        13 => *trees = trees.iter().cloned().collect(),
        // A key is given twice, and a block is.
        14 if count > 0 => trees.push_back(trees[at].clone()),
        15 if count < 300 => trees.append(trees.clone()),
        _ => {}
    }
}

// Whatever is done to the vector and the filter, what is kept says the same as what a
// list says that never saw them before, and knows every length by its key that it could.
#[test]
fn after_any_edits_the_blocks_are_those_made_anew() {
    for seed in 1..=60 {
        let mut chance = numbers(seed);
        let mut new = 0;
        let mut trees = Vector::new();
        let mut list = List::default();
        let mut known: HashMap<String, f32> = HashMap::new();
        let mut least = 0;
        for step in 0..60 {
            for _ in 0..chance(3) {
                edit(&mut trees, &mut new, &mut chance);
            }
            if chance(4) == 0 {
                least = chance(6) as Least;
            }
            list.view(&trees, least);
            let there: HashSet<_> = trees.iter().map(|tree| tree.name.to_string()).collect();
            known.retain(|name, _| there.contains(name));
            let anew = List::anew(&trees, least);
            assert_eq!(list.items.blocks.len(), anew.blocks.len());
            for ((first, kept), (other, new)) in list.items.blocks.iter().zip(&anew.blocks) {
                assert_eq!((first, &kept.keys.names), (other, &new.keys.names));
                assert_eq!(kept.shown.each, new.shown.each);
                assert_eq!(kept.sums(), kept.sums_of(0..kept.len()), "step {step}");
            }
            if anew.given_twice().is_empty() {
                assert_says(&anew, &trees, least, &HashMap::new());
                assert_says(&list.items, &trees, least, &known);
                for _ in 0..chance(20).min(trees.len()) {
                    let at = chance(trees.len());
                    let length = 5.0 + chance(90) as f32 * 0.7;
                    list.items.laid_out(at, length);
                    known.insert(trees[at].name.to_string(), length);
                }
            } else {
                // Two of one key may each have a length of its own.
                assert_eq!(list.items.given_twice(), anew.given_twice());
                for name in there.into_iter().map(Name::from) {
                    assert_eq!(list.items.number(&name), anew.number(&name));
                }
                trees = Vector::new();
            }
        }
    }
}

// What is asked again: nothing where nothing changed, the leaf of an item that did, a
// filter of every item once and no key, and a new order all of it.
#[test]
fn only_what_changed_is_asked() {
    let mut trees: Vector<_> = (0..10_000).map(|at| tree(at, at % 5)).collect();
    let mut list = List::default();
    assert_eq!(list.view(&trees, 0), (10_000, 10_000));
    assert_eq!(list.view(&trees, 0), (0, 0));
    assert_eq!(list.view(&trees.clone(), 0), (0, 0));
    trees[5000].age += 1;
    let (keys, shown) = list.view(&trees, 0);
    assert!((1..=64).contains(&keys) && shown == keys, "{keys}, {shown}");
    trees.push_back(tree(10_000, 0));
    let (keys, _) = list.view(&trees, 0);
    assert!((1..=64).contains(&keys), "{keys}");
    // To take one out, `imbl` splits the vector there and joins the two again, and cuts
    // the leaves of one node anew as it does: 64 of 64.
    let one = trees.remove(7000);
    trees.push_front(one);
    let (keys, _) = list.view(&trees, 0);
    assert!((1..=65 * 64).contains(&keys), "{keys}");
    assert_eq!(list.view(&trees, 3), (0, 10_001));
    assert_eq!(list.view(&trees, 3), (0, 0));
    trees.sort_by(|a, b| b.name.cmp(&a.name));
    assert_eq!(list.view(&trees, 3), (10_001, 10_001));
}

// The same through a list as an application writes it, with what its state keeps: two
// groups, one of which has two vectors. A tree that goes from the one group to the other
// takes its length along.
#[test]
fn a_list_asks_only_what_changed_from_view_to_view() {
    use crate::view::{Group, Kind, Label, List, ListState, list};
    let state = ListState::new();
    let some = |from: u32| -> Vector<_> { (from..from + 1000).map(|at| tree(at, 0)).collect() };
    let (mut pines, elms, mut oaks) = (some(0), some(1000), some(2000));
    let view = |pines: &Vector<Tree>, oaks: &Vector<Tree>| {
        ASKED.set((0, 0));
        let part = |tree: &Tree| Label::new(tree.name.to_string());
        let hill = Group::new(Kind::RowList, "hill")
            .rows(rows(pines, &0), part)
            .rows(rows(&elms, &0), part);
        let shore = Group::new(Kind::RowList, "shore").rows(rows(oaks, &0), part);
        let _: List<'_, ()> = list(&state, |_| ()).groups([hill, shore]);
        ASKED.take()
    };
    let latest = || state.reader.borrow().latest.clone();
    assert_eq!(view(&pines, &oaks), (3000, 3000));
    assert_eq!(view(&pines, &oaks), (0, 0));
    let last = Name::from("tree-999");
    assert_eq!(latest().number(&last), Some(999));
    latest().laid_out(999, 77.0);
    oaks.push_back(pines.pop_back().expect("there are pines"));
    // The leaf at the end of each of the two.
    let (keys, shown) = view(&pines, &oaks);
    assert!(
        (1..=128).contains(&keys) && shown == keys,
        "{keys}, {shown}"
    );
    assert_eq!(latest().number(&last), Some(2999));
    assert_eq!(latest().length(2999), 77.0);
    assert_eq!(view(&pines, &oaks), (0, 0));
}

// A vector so small that its items are in the vector itself is changed where it is, so
// the item is at the address it was at. The change is seen.
#[test]
fn a_very_small_vector_changed_in_place_is_seen() {
    let mut letters: Vector<u8> = [1, 2, 3].into_iter().collect();
    assert!(letters.is_inline());
    let mut kept = None;
    let mut view = |letters: &Vector<u8>| {
        let rows = Rows::of(letters, |letter| format!("letter-{letter}"));
        let (blocks, now) = rows.compare(kept.take());
        kept = Some(now);
        Items::after(&Items::default(), vec![("letters".into(), blocks)])
    };
    assert!(view(&letters).has(&"letter-2".into()));
    letters[1] = 9;
    let items = view(&letters);
    assert!(items.has(&"letter-9".into()) && !items.has(&"letter-2".into()));
}

// A key is given to two items, one by one or a whole leaf of them, and then the first of
// the two goes. The other is found.
#[test]
fn a_key_given_twice_is_found_where_it_is_left() {
    let trees: Vector<_> = (0..256).map(|at| tree(at, 0)).collect();
    let mut one_more = trees.clone();
    one_more.push_back(trees[0].clone());
    let mut all_again = trees.clone();
    all_again.append(trees.clone());
    for (twice, count, left_from) in [(one_more, 1, 1), (all_again, 256, 256)] {
        let mut list = List::default();
        list.view(&trees, 0);
        list.view(&twice, 0);
        assert_eq!(list.items.given_twice().len(), count);
        assert_eq!(list.items.number(&"tree-0".into()), Some(0));
        let left = twice.clone().split_off(left_from);
        list.view(&left, 0);
        assert_eq!(list.items.given_twice(), []);
        for (at, tree) in left.iter().enumerate() {
            let name = tree.name.to_string().into();
            assert_eq!(list.items.number(&name), Some(at), "{name:?}");
        }
    }
}

// The same vector, asked for its keys or its filter by another function, is asked anew.
#[test]
fn another_function_is_asked() {
    let trees: Vector<_> = (0..200).map(|at| tree(at, at % 5)).collect();
    let by_name = Rows::of(&trees, |tree| tree.name.to_string());
    let (_, kept) = by_name.compare(None);
    let by_age = Rows::of(&trees, |tree| format!("{} years, {}", tree.age, tree.name));
    let (blocks, kept) = by_age.compare(Some(kept));
    let items = Items::after(&Items::default(), vec![("wood".into(), blocks)]);
    assert!(items.has(&"1 years, tree-1".into()));
    let by_age = by_age.shown_by(&(), |(), tree| tree.age == 4);
    let (blocks, _) = by_age.compare(Some(kept));
    let items = Items::after(&items, vec![("wood".into(), blocks)]);
    assert_eq!(items.first_shown(0..200), Some(4));
}

// Run in release mode with `--ignored --nocapture`, with nothing else running.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_a_comparison() {
    println!("| items | what | median, ms | 95th, ms |");
    println!("|---|---|---|---|");
    for count in [1000, 10_000] {
        let trees: Vector<_> = (0..count).map(|at| tree(at, at % 5)).collect();
        let turned: Vector<_> = trees.iter().rev().cloned().collect();
        let time = |what: &str, run: &mut dyn FnMut(usize) -> Duration| {
            let mut times: Vec<_> = (0..63).map(run).skip(3).collect();
            times.sort();
            let ms = |at: usize| times[at].as_secs_f64() * 1e3;
            println!("| {count} | {what} | {:.3} | {:.3} |", ms(30), ms(57));
        };
        let view = |list: &mut List, trees: &Vector<Tree>, least| {
            let started = Instant::now();
            black_box(list.view(trees, least));
            started.elapsed()
        };
        let seen = || {
            let mut list = List::default();
            list.view(&trees, 0);
            for at in 0..count as usize {
                list.items.laid_out(at, 30.0 + (at % 7) as f32);
            }
            list
        };
        time("the first view", &mut |_| {
            view(&mut List::default(), &trees, 0)
        });
        let mut list = seen();
        time("nothing changed", &mut |_| view(&mut list, &trees, 0));
        let mut more = trees.clone();
        time("the last item grew", &mut |_| {
            more[count as usize - 1].age += 1;
            view(&mut list, &more, 0)
        });
        time("one added at the end", &mut |at| {
            more.push_back(tree(count + at as u32, 0));
            view(&mut list, &more, 0)
        });
        time("one moved to the top", &mut |_| {
            let one = more.remove(count as usize / 2);
            more.push_front(one);
            view(&mut list, &more, 0)
        });
        time("the filter changed", &mut |at| {
            view(&mut list, &more, at as u32 % 5)
        });
        let mut list = seen();
        time("a new order", &mut |at| {
            view(&mut list, [&turned, &trees][at % 2], 0)
        });
        time("the same in a vector made anew", &mut |_| {
            let anew = trees.iter().cloned().collect();
            view(&mut list, &anew, 0)
        });
    }
}
