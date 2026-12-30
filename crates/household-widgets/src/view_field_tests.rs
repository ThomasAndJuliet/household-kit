// SPDX-License-Identifier: GPL-3.0-only

//! The fields of a form (`view_field.rs`): where the label, the control and the line stand,
//! what a person who types keeps, and what assistive technology is told.

use super::*;
use crate::ShortTextBox;
use crate::short_text_box::Action;
use crate::spacing::{SPACE_M, SPACE_S, SPACE_XXXS, control_height};
use crate::text_style::tests::WithInterfaceSize;
use crate::view::part_tests::{boxes_in, mistakes_in, named};
use crate::view::{Choice, Dropdown, InterfaceSize, Mistake, Switch, TextEntry, TextStyle, stages};
use crate::window::fixture::Mounted;
use cosmic::Element;
use cosmic::iced::keyboard::{self, Modifiers, key};
use cosmic::iced::{Event, Point, Size, mouse};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Typed(Action),
    Rings(bool),
    Warns(u8),
}

/// A box that lives as long as a mounted view's elements are asked to
fn kept(typed: ShortTextBox) -> &'static ShortTextBox {
    Box::leak(Box::new(typed))
}

fn entry(typed: &'static ShortTextBox) -> TextEntry<'static, Sent> {
    TextEntry::new(typed, Sent::Typed)
}

fn harbour() -> Field<'static, Sent> {
    Field::new("Harbour", entry(kept(ShortTextBox::starting_with("elm"))))
}

fn bell() -> Field<'static, Sent> {
    Field::new("Bell", Switch::new(true, Sent::Rings))
}

fn warning() -> Field<'static, Sent> {
    let hours = [1, 2].map(|hours| Choice::new(hours, format!("{hours} hours")));
    Field::new("Warn before", Dropdown::new(hours, &1, Sent::Warns))
}

/// The room in which a label stands beside an entry, and not a pixel less
fn least_beside() -> f32 {
    measures::FIELD_LABEL.pixels() + SPACE_S + measures::ENTRY.pixels()
}

// Beside its control a label is as wide as every other of the form, and on the line of the
// control; the controls begin at one place: a box by its edge, and a dropdown, whose box is
// not seen, by its word. Above it stands close to its own control.
#[test]
fn the_labels_stand_beside_their_controls_or_all_above_them() {
    for size in InterfaceSize::ALL {
        let _size = WithInterfaceSize::set(size);
        // A dropdown's list is its window's
        let _window = crate::window::Context::default().enter();
        let form = fields([harbour(), bell(), warning()]);
        let found = |wide| boxes_in(&form, wide, 400.0);
        let wide = found(least_beside());
        // How far the box of each reaches before what is seen of it
        let (hangs, _) = crate::dropdown::face_space();
        let names = [("Harbour", 0.0), ("Bell", 0.0), ("Warn before", hangs)];
        let controls = names.map(|(name, _)| named(&wide, &format!("{name}/control")));
        for (control, (_, hangs)) in controls.into_iter().zip(names) {
            assert_eq!(control.x + hangs, measures::FIELD_LABEL.pixels() + SPACE_S);
            assert_eq!(control.height, control_height(), "{size:?}");
        }
        for pair in controls.windows(2) {
            assert_eq!(pair[1].y - pair[0].y - pair[0].height, SPACE_M);
        }
        let narrow = found(least_beside() - 1.0);
        for (name, _) in names {
            let [field, control] = [name.into(), format!("{name}/control")];
            let (field, control) = (named(&narrow, &field), named(&narrow, &control));
            // No box hangs over the edge of the view
            assert_eq!(control.x, 0.0);
            let label = TextStyle::Interface.line();
            assert_eq!(control.y - field.y, label + SPACE_XXXS, "{size:?}");
        }
        // In a card there is room for it, and the word is under the edge of the boxes
        let card = frame(Kind::Card, form);
        let inset = Kind::Card.inset().left;
        let narrow = boxes_in(&card, least_beside() - 1.0 + 2.0 * inset, 400.0);
        for (name, hangs) in names {
            let control = named(&narrow, &format!("{name}/control"));
            assert_eq!(control.x + hangs, inset, "{name}");
        }
    }
}

// A field is as long as what it holds, and its box is still the entry's.
#[test]
fn a_control_is_no_longer_than_was_said() {
    let short = harbour().up_to(measures::ENTRY).named("one");
    let form = column(Kind::RowList, [short.into_part()]);
    for wide in [500.0, 200.0] {
        let control = named(&boxes_in(&form, wide, 400.0), "one/control");
        assert_eq!(control.width, measures::ENTRY.pixels());
    }
}

// A problem takes the helper's place and moves nothing below it, under an entry and under
// any other control. Where it is gone the helper is back.
#[test]
fn a_problem_takes_the_helpers_place() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let high = |helper: Option<&str>, problem: Option<&str>| {
        [harbour(), bell()].map(|field| {
            let field = match helper {
                Some(words) => field.helper(words),
                None => field,
            };
            let form = column(Kind::RowList, [field.problem(problem).named("one").into()]);
            named(&boxes_in(&form, 400.0, 400.0), "one").height
        })
    };
    let alone = high(None, None);
    let helped = high(Some("On the chart"), None);
    assert_eq!(alone, [control_height(); 2]);
    let line = SPACE_XXXS + TextStyle::Caption.line();
    assert_eq!(helped, alone.map(|high| high + line));
    assert_eq!(high(None, Some("No such tree")), helped);
    assert_eq!(high(Some("On the chart"), Some("No such tree")), helped);
}

fn typing(letter: &'static str) -> Event {
    let key = keyboard::Key::Character(letter.into());
    Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        modifiers: Modifiers::empty(),
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        text: Some(letter.into()),
        repeat: false,
    })
}

// A person types into the second field while the window is made narrower, a problem comes,
// and the field before theirs goes. They notice nothing of it.
#[test]
fn typing_goes_on_as_the_form_changes_round_it() {
    let typed = Rc::new(RefCell::new(ShortTextBox::<()>::starting_with("elm")));
    let (problem, first) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(true)));
    let view = {
        let (typed, problem, first) = (typed.clone(), problem.clone(), first.clone());
        move || -> Element<'static, Sent> {
            let now = kept(ShortTextBox::starting_with(typed.borrow().value()));
            let harbour = Field::new("Harbour", entry(now)).problem(problem.get());
            let before = first.get().then(bell);
            let form = fields(before.into_iter().chain([harbour]));
            stages([] as [Part<'_, Sent>; 0], form).into()
        }
    };
    let types = |window: &mut Mounted, letter| {
        for sent in window.send(&view, &[typing(letter)]) {
            let Sent::Typed(action) = sent else {
                panic!("{sent:?}");
            };
            typed.borrow_mut().perform(action);
        }
        window.frame(&view, Instant::now());
    };
    let mut window = Mounted::new(Size::new(400.0, 300.0));
    window.frame(&view, Instant::now());
    let below_the_bell = control_height() + SPACE_M + 16.0;
    window.press(
        &view,
        Point::new(390.0, below_the_bell),
        mouse::Button::Left,
    );
    types(&mut window, "a");
    window.resize(Size::new(200.0, 300.0));
    types(&mut window, "b");
    problem.set(Some("No such tree"));
    types(&mut window, "c");
    first.set(false);
    window.frame(&view, Instant::now());
    types(&mut window, "d");
    window.resize(Size::new(400.0, 300.0));
    types(&mut window, "e");
    assert_eq!(typed.borrow().value(), "elmabcde");
}

// Two fields of one name would be taken for each other, and are reported; a name tells them
// apart. A field in order has nothing to report.
#[test]
fn two_fields_with_one_label_are_reported() {
    let found = |form| {
        let found = mistakes_in(form);
        found
            .into_iter()
            .map(|(_, mistake)| mistake)
            .collect::<Vec<_>>()
    };
    let twice = found(fields([harbour(), harbour()]));
    let is_twice = |mistake: &Mistake| matches!(mistake, Mistake::NamePathUsedTwice { .. });
    assert!(twice.iter().any(is_twice), "{twice:?}");
    assert_eq!(
        found(fields([harbour(), harbour().named("other"), bell()])),
        []
    );
    let silent = found(harbour().problem(Some(" ")).into());
    assert_eq!(silent, [Mistake::StatusWithNoWords]);
    let silent = found(bell().problem(Some(" ")).into());
    assert_eq!(silent, [Mistake::StatusWithNoWords]);
}

/// What `form` tells assistive technology: each node's name or words, and its description
#[cfg(feature = "a11y")]
fn told(form: Part<'static, Sent>) -> Vec<(String, String)> {
    use cosmic::iced::advanced::widget::Tree;
    use cosmic::iced::advanced::{Layout, layout};
    let renderer = crate::test_renderer::renderer();
    let mut element: Element<'_, Sent> = stages([] as [Part<'_, Sent>; 0], form).into();
    let mut tree = Tree::new(&element);
    tree.diff(&mut element);
    let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 300.0));
    let node = (element.as_widget_mut()).layout(&mut tree, &renderer, &limits);
    let away = mouse::Cursor::Unavailable;
    let told = (element.as_widget()).a11y_nodes(Layout::new(&node), &tree, away);
    let says = |words: Option<&str>| words.unwrap_or_default().to_owned();
    (told.root().iter().chain(told.children()))
        .map(|node| node.node())
        .map(|node| {
            (
                says(node.label().or(node.value())),
                says(node.description()),
            )
        })
        .collect()
}

// The control is called by its label. What is under an entry is told as the entry's, and
// what is under another control is read as it stands there.
#[cfg(feature = "a11y")]
#[test]
fn a_label_belongs_to_its_control() {
    let harbour = harbour().helper("On the chart");
    let said = told(fields([
        harbour.problem(Some("No such tree")),
        bell().helper("At high tide"),
    ]));
    let is_said = |words: &str, more: &str| {
        said.iter()
            .any(|(is, and)| (is.as_str(), and.as_str()) == (words, more))
    };
    assert!(is_said("Harbour", "No such tree"), "{said:?}");
    assert!(is_said("At high tide", ""), "{said:?}");
    // Each label as it stands there, and the switch by it
    assert_eq!(
        said.iter().filter(|(is, _)| is == "Bell").count(),
        2,
        "{said:?}"
    );
    assert!(said.iter().all(|(is, _)| is != "On the chart"), "{said:?}");
}
