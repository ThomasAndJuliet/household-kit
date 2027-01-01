// SPDX-License-Identifier: GPL-3.0-only

//! Rows of a group that choose their arrangement together.

use super::*;
use crate::list_state::{Boxes, ScrolledList};
use crate::problem::Mistake;
use crate::test_renderer::renderer;
use crate::view::part_tests::block;
use crate::view::{
    ColumnWidth, Group, IntoPart, Kind, Label, ListState, Part as Row, Rows, View, list, measures,
    row, stages,
};

fn arrangements(label: &str, end: f32) -> [Row<'_, ()>; 2] {
    let line = row(
        Kind::RowList,
        [Label::new(label).named("wide"), block(end, 20.0).into()],
    );
    [
        line,
        row(
            Kind::RowList,
            [Label::new(label).shrinks_to(measures::RAIL).named("narrow")],
        ),
    ]
}

fn view<'a>(
    state: &ListState,
    names: &'a imbl::Vector<String>,
    made: &'a Cell<usize>,
) -> View<'a, ()> {
    let group = Group::alike(Kind::RowList, "wood")
        .sticky_heading(block(80.0, 20.0))
        .rows(Rows::of(names, |s| s.clone()), |name| {
            made.set(made.get() + 1);
            arrangements(name, 40.0)
        });
    let rows = list(state, |_| ())
        .groups([group])
        .in_one_column(ColumnWidth::between(measures::RAIL, measures::SEARCH));
    stages([] as [Row<'_, ()>; 0], rows)
}

#[test]
fn short_and_long_samples_choose_together() {
    let renderer = renderer();
    let state = ListState::new();
    let made = Cell::default();
    let mut names = imbl::vector![
        "Fir".to_owned(),
        "A very long name for a small tree".to_owned(),
        "Ash".to_owned()
    ];
    for count in [3, 2] {
        let view = view(&state, &names, &made);
        for (width, suffix) in [(190.0, "/narrow"), (220.0, "/wide")] {
            let room = Size::new(width, 120.0);
            let boxes = view.shown(&renderer, room).boxes();
            assert_eq!(
                boxes
                    .iter()
                    .filter(|(path, _)| path.ends_with(suffix))
                    .count(),
                count,
                "{boxes:?}"
            );
            assert_eq!(view.problems(&renderer, room), []);
        }
        drop(view);
        names.pop_front();
    }
}

#[test]
fn a_different_fixed_part_is_named_even_in_an_unshown_stage() {
    let state = ListState::new();
    let group = Group::alike(Kind::RowList, "wood").items(
        [("ash", 40.0), ("elm", 60.0)],
        |(name, _)| *name,
        |(name, end)| arrangements(name, end),
    );
    let list = list(&state, |_| ()).whole().groups([group]);
    let view = stages(
        [] as [Row<'_, ()>; 0],
        list.in_one_column(ColumnWidth::up_to(measures::SEARCH)),
    );
    let found = view.problems(&renderer(), Size::new(170.0, 100.0));
    assert!(
        found.iter().any(|p| p.part.ends_with("/elm")
            && matches!(p.mistake, Mistake::DifferentRowWidth { arrangement: 1, .. })),
        "{found:?}"
    );
}

#[test]
fn one_sample_per_stage_whatever_the_length() {
    let renderer = renderer();
    let cost = |n: usize| {
        let mut state = ListState::new();
        let names = (0..n).map(|i| format!("oak-{i}")).collect();
        let made = Cell::default();
        let list = ScrolledList::new(&state, |_| ());
        list.reader
            .borrow_mut()
            .laid_out(Rc::new(Boxes::default()), 80.0, 0.0);
        let mut counts = Vec::new();
        for at in [0, n / 2] {
            state.reveal(format!("oak-{at}"), crate::view::Reveal::Start);
            made.set(0);
            let view = view(&state, &names, &made);
            for width in [190.0, 220.0] {
                PROBES.set(0);
                assert!(
                    view.shown(&renderer, Size::new(width, 80.0))
                        .stage()
                        .is_some()
                );
                assert_eq!(PROBES.get(), 2);
            }
            counts.push(made.get());
        }
        counts
    };
    assert_eq!(cost(10), cost(10_000));
}

// It stops as the view is laid out in a window. What only asks about a view, as
// `View::problems` does, goes on and says which row it is.
#[test]
fn a_development_build_stops_at_rows_that_differ() {
    let stops = |end: f32| {
        let show = || -> Element<'static, ()> {
            let group = Group::alike(Kind::RowList, "wood").items(
                [("ash", 40.0), ("elm", end)],
                |(name, _)| *name,
                |(name, end)| arrangements(name, end),
            );
            let list = list(&ListState::new(), |_| ()).groups([group]);
            let column = ColumnWidth::between(measures::RAIL, measures::SEARCH);
            stages([] as [Row<'_, ()>; 0], list.in_one_column(column)).into()
        };
        let mut window = crate::window::fixture::Mounted::new(Size::new(220.0, 100.0));
        let frame = || window.frame(&show, std::time::Instant::now());
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(frame));
        stopped
            .err()
            .map(|said| *said.downcast::<String>().expect("words"))
    };
    assert_eq!(stops(40.0), None);
    let said = stops(60.0).expect("it stops");
    assert!(said.contains("wood"), "{said}");
}
