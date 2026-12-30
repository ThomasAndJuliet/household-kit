// SPDX-License-Identifier: GPL-3.0-only

//! Which toasts there are and which are shown, without a window

use super::*;

type Trees = Toasts<&'static str>;

fn shown(toasts: &Trees) -> Vec<&str> {
    toasts.shown().map(|toast| toast.words.as_str()).collect()
}

fn number(toasts: &Trees, words: &str) -> Number {
    let toast = toasts.toasts.values().find(|toast| toast.words == words);
    toast.expect("it is kept").number
}

/// The toast that reads `words` now
fn which(toasts: &Trees, words: &str) -> Which {
    let toast = toasts.toasts.values().find(|toast| toast.words == words);
    toast.expect("it is kept").which()
}

fn did(toasts: &mut Trees, did: Did) -> Option<&'static str> {
    toasts.update(ToastEvent(did))
}

#[test]
fn a_sixth_pushes_out_the_oldest() {
    let mut toasts = Trees::new();
    for words in ["1", "2", "3", "4", "5", "6"] {
        toasts.done(words, None);
    }
    assert_eq!(shown(&toasts), ["6", "5", "4", "3", "2"]);
    // It does not come back when there is room
    let six = number(&toasts, "6");
    assert_eq!(did(&mut toasts, Did::RanOut(six)), None);
    assert_eq!(shown(&toasts), ["5", "4", "3", "2"]);
}

#[test]
fn a_lasting_one_waits_behind_and_comes_back() {
    let mut toasts = Trees::new();
    toasts.ended("count", Meaning::Failure, "Not counted");
    for words in ["1", "2", "3", "4", "5"] {
        toasts.done(words, None);
    }
    assert_eq!(shown(&toasts), ["5", "4", "3", "2", "1"]);
    let one = number(&toasts, "1");
    did(&mut toasts, Did::RanOut(one));
    assert_eq!(shown(&toasts), ["5", "4", "3", "2", "Not counted"]);
}

/// One that is in sight is changed where it stands. One that waits would say its news
/// to nobody there
#[test]
fn the_same_key_changes_the_one_that_is_shown() {
    let mut toasts = Trees::new();
    toasts.ended("harbour", Meaning::Failure, "Cannot reach the harbour");
    let before = number(&toasts, "Cannot reach the harbour");
    toasts.done("Felled the elm", None);
    toasts.ended("harbour", Meaning::Success, "Reached the harbour");
    assert_eq!(shown(&toasts), ["Felled the elm", "Reached the harbour"]);
    assert_eq!(number(&toasts, "Reached the harbour"), before);

    for words in ["1", "2", "3", "4"] {
        toasts.done(words, None);
    }
    assert_eq!(shown(&toasts), ["4", "3", "2", "1", "Felled the elm"]);
    toasts.ended("harbour", Meaning::Failure, "The harbour is closed");
    let now = ["The harbour is closed", "4", "3", "2", "1"];
    assert_eq!(shown(&toasts), now);
    let behind = toasts.all().filter(|(_, is_behind)| *is_behind);
    assert_eq!(behind.count(), 1, "the elm, and no second one");
}

#[test]
fn an_undo_is_had_once_and_never_after() {
    let mut toasts = Trees::new();
    toasts.done("Felled the elm", Some("elm"));
    toasts.done("Felled the pine", Some("pine"));
    let [elm, pine] = ["Felled the elm", "Felled the pine"].map(|it| number(&toasts, it));
    assert_eq!(did(&mut toasts, Did::Undone(elm)), Some("elm"));
    assert_eq!(did(&mut toasts, Did::Undone(elm)), None);
    did(&mut toasts, Did::RanOut(pine));
    assert_eq!(did(&mut toasts, Did::Undone(pine)), None);
    assert_eq!(shown(&toasts), [""; 0]);
}

/// A press that began on it is not lost, though others came before it ended
#[test]
fn the_undo_of_one_that_is_pushed_out_is_there_until_it_has_gone() {
    let mut toasts = Trees::new();
    toasts.done("Felled the elm", Some("elm"));
    let elm = number(&toasts, "Felled the elm");
    for words in ["1", "2", "3", "4", "5", "6", "7"] {
        toasts.done(words, None);
    }
    assert_eq!(did(&mut toasts, Did::Undone(elm)), Some("elm"));
}

#[test]
fn details_are_copied_until_there_are_others() {
    let is_copied = |toasts: &Trees| {
        let toast = toasts.shown().next();
        toast.is_some_and(|toast| toast.details.are_copied())
    };
    let mut toasts = Trees::new();
    let fails = |toasts: &mut Trees, report: &str| {
        (toasts.ended("count", Meaning::Failure, "Not counted")).details(report);
    };
    fails(&mut toasts, "a gull");
    let count = which(&toasts, "Not counted");
    did(&mut toasts, Did::Copied(count));
    assert!(is_copied(&toasts));
    fails(&mut toasts, "a gull");
    assert!(is_copied(&toasts), "they are the same");
    fails(&mut toasts, "two gulls");
    assert!(!is_copied(&toasts));
}

/// A window that is given what another's toasts were sent does nothing with it
#[test]
fn an_event_is_of_one_windows_toasts() {
    let [mut harbour, mut hill] = [Trees::new(), Trees::new()];
    harbour.done("Felled the elm", Some("elm"));
    hill.done("Felled the pine", Some("pine"));
    let elm = number(&harbour, "Felled the elm");
    assert_eq!(did(&mut hill, Did::Undone(elm)), None);
    assert_eq!(shown(&hill), ["Felled the pine"]);
    assert_eq!(did(&mut harbour, Did::Undone(elm)), Some("elm"));
}

/// What a person did about the first words does nothing to those that came since
#[test]
fn an_event_is_for_what_the_toast_said_then() {
    let mut toasts = Trees::new();
    toasts.ended("harbour", Meaning::Success, "Reached the harbour");
    let reached = which(&toasts, "Reached the harbour");
    let failure = toasts.ended("harbour", Meaning::Failure, "Lost the harbour");
    failure.details("a gull");
    for event in [
        Did::Closed(reached),
        Did::Opened(reached, true),
        Did::Copied(reached),
    ] {
        did(&mut toasts, event);
    }
    assert_eq!(shown(&toasts), ["Lost the harbour"]);
    let toast = toasts.shown().next().expect("it is shown");
    assert!(!toast.details.are_open && !toast.details.are_copied());
    let lost = which(&toasts, "Lost the harbour");
    did(&mut toasts, Did::Closed(lost));
    assert_eq!(shown(&toasts), [""; 0]);
}
