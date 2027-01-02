// SPDX-License-Identifier: GPL-3.0-only

//! What an application is told of what is selected.

use super::*;
use crate::problem::Mistake;
use crate::view::Passage;

fn told(parts: Parts) -> Part<'static, Sent> {
    column(Kind::GroupRelated, parts)
        .read_together()
        .on_passage(Sent::Passage)
}

fn two_verses() -> Parts {
    vec![
        told(vec![
            words(TITLE).named("title"),
            words(PARAGRAPH).named("verse"),
        ]),
        words(ROW),
    ]
}

fn passage(name: &'static str, bytes: Range<usize>) -> Sent {
    let passage = Passage::within(name, bytes);
    assert!(passage.is_some());
    Sent::Passage(passage)
}

fn sent(app: &mut App) -> Vec<Sent> {
    std::mem::take(&mut app.sent)
}

// --- When ---

#[test]
fn an_application_is_told_once_the_pointer_is_let_go() {
    let mut app = App::new(two_verses);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.point(from);
    app.down(from);
    app.point(to);
    assert_eq!(sent(&mut app), []);
    app.up();
    assert_eq!(sent(&mut app), [passage("verse", 4..9)]);
    app.point(from);
    app.send(&[key_down(Named::Shift)]);
    assert_eq!(sent(&mut app), []);

    // Dragged the other way it is the same passage
    app.drag(to, from);
    assert_eq!(sent(&mut app), [passage("verse", 4..9)]);
}

#[test]
fn it_is_told_that_a_selection_has_gone_and_once() {
    let mut app = App::new(two_verses);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    app.send(&[key_down(Named::Escape)]);
    app.send(&[key_down(Named::Escape)]);
    assert_eq!(
        sent(&mut app),
        [passage("verse", 4..9), Sent::Passage(None)]
    );

    // A click selects nothing
    let beside = app.at(TITLE, 3);
    app.click(beside);
    assert_eq!(sent(&mut app), []);
    app.drag(from, to);
    app.click(beside);
    assert_eq!(
        sent(&mut app),
        [passage("verse", 4..9), Sent::Passage(None)]
    );

    // What is selected elsewhere is not this part's
    app.drag(from, to);
    let (from, to) = (app.at(ROW, 0), app.at(ROW, 6));
    app.drag(from, to);
    assert_eq!(app.selected().as_deref(), Some("Willow"));
    assert_eq!(
        sent(&mut app),
        [passage("verse", 4..9), Sent::Passage(None)]
    );
}

#[test]
fn it_is_told_that_a_text_changed_or_went() {
    let mut app = App::new(two_verses);
    let (from, to) = (app.at(PARAGRAPH, 4), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    sent(&mut app);
    app.shows(|| vec![told(vec![words(ROW).named("verse")])]);
    app.send(&[]);
    assert_eq!(sent(&mut app), [Sent::Passage(None)]);
}

#[test]
fn ctrl_a_tells_it_too() {
    let mut app = App::new(two_verses);
    let at = app.at(PARAGRAPH, 4);
    app.click(at);
    app.ctrl('a');
    let view = app.view();
    app.sent.extend(app.window.frame(&view, Instant::now()));
    let sent = sent(&mut app);
    let [Sent::Passage(Some(passage))] = &sent[..] else {
        panic!("{sent:?}");
    };
    let ends = [passage.begins(), passage.ends()].map(|at| (at.text(), at.at()));
    assert_eq!(ends, [("title", 0), ("verse", PARAGRAPH.len())]);
}

// --- Which ---

#[test]
fn a_passage_goes_from_one_text_to_the_next() {
    let mut app = App::new(two_verses);
    let (from, to) = (app.at(TITLE, 8), app.at(PARAGRAPH, 9));
    app.drag(from, to);
    let sent = sent(&mut app);
    let [Sent::Passage(Some(passage))] = &sent[..] else {
        panic!("{sent:?}");
    };
    let ends = [passage.begins(), passage.ends()].map(|at| (at.text(), at.at()));
    assert_eq!(ends, [("title", 8), ("verse", 9)]);
}

#[test]
fn an_item_of_a_list_is_known_by_its_key() {
    let state = a_list_state();
    let list = move || {
        let rows = rows(state, None, |group| group).into_iter();
        rows.map(|list| list.on_passage(Sent::Passage)).collect()
    };
    let mut app = App::new(list);
    let (from, to) = (app.at("Tree number 3", 5), app.at("Tree number 3", 11));
    app.drag(from, to);
    let mut sent = sent(&mut app);
    sent.retain(|sent| *sent != Sent::Scrolled);
    assert_eq!(sent, [passage("tree-3", 5..11)]);
}

// --- What is wrong ---

#[test]
fn a_text_that_cannot_be_told_apart_is_reported() {
    let problems = |parts: Parts| -> Vec<(String, String, Mistake)> {
        let view = stages(
            [] as [Part<'_, Sent>; 0],
            column(Kind::GroupSeparate, parts),
        );
        let found = view.problems(&crate::test_renderer::renderer(), Size::new(400.0, 320.0));
        let found = found.into_iter();
        (found.map(|it| (it.part, it.holder, it.mistake))).collect()
    };
    assert_eq!(problems(two_verses()), []);
    let nameless = Mistake::PassageInATextWithNoName;
    let card = told(vec![words(ROW)]).named("card");
    assert_eq!(
        problems(vec![card]),
        [(String::new(), "card".into(), nameless)]
    );
    let held = |holder: &'static str| {
        column(Kind::GroupRelated, [words(ROW).named("verse")]).named(holder)
    };
    let twice = Mistake::PassageInTextsOfOneName { texts: 2 };
    assert_eq!(
        problems(vec![told(vec![held("one"), held("two")])]),
        [("verse".into(), String::new(), twice)]
    );
    // What is pressed is not read
    let button = ActionButton::secondary(BUTTON, Sent::Pressed).into();
    assert_eq!(problems(vec![told(vec![button])]), []);
}
