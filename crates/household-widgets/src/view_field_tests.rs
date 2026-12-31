// SPDX-License-Identifier: GPL-3.0-only

//! The fields of a form (`view_field.rs`): where the label, the control and the line stand,
//! what a person who types keeps, and what assistive technology is told.

use super::*;
use crate::menu::{Menu, MenuItem};
use crate::short_text_box::Action;
use crate::spacing::{SPACE_M, SPACE_S, SPACE_XXXS, control_height};
use crate::text_style::tests::WithInterfaceSize;
use crate::view::part_tests::{boxes_in, mistakes_in, named};
use crate::view::{
    Choice, Dropdown, InterfaceSize, MenuButton, Mistake, Switch, TextEntry, TextStyle, row, stages,
};
use crate::window::fixture::{Mounted, key_down, typing};
use crate::{ButtonLook, ShortTextBox};
use cosmic::Element;
use cosmic::iced::keyboard::key;
use cosmic::iced::{Point, Size, mouse};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Typed(Action),
    Rings(bool),
    Warns(u8),
    /// What was done in the box of that number
    Into(usize, Action),
    Came,
    Went,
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
        }
        // A switch is lower than the line it stands in the middle of
        for pair in controls.windows(2) {
            let apart = pair[1].center_y() - pair[0].center_y();
            assert_eq!(apart, control_height() + SPACE_M, "{size:?}");
        }
        let narrow = found(least_beside() - 1.0);
        for (name, _) in names {
            let [field, control] = [name.into(), format!("{name}/control")];
            let (field, control) = (named(&narrow, &field), named(&narrow, &control));
            // No box hangs over the edge of the view
            assert_eq!(control.x, 0.0);
            let label = TextStyle::Interface.line();
            let line = control.center_y() - control_height() / 2.0;
            assert_eq!(line - field.y, label + SPACE_XXXS, "{size:?}");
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

// A label that is too long for its room beside the control is on two lines, one word that is
// too long too, and the control begins where the others do. It takes no more room for it.
#[test]
fn a_long_label_leaves_its_control_in_line() {
    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    let line = TextStyle::Interface.line();
    let least = measures::FIELD_LABEL.pixels();
    for (label, word) in [
        ("Hours before low tide", false),
        ("Harbourmastershipping", true),
    ] {
        let long = TextStyle::Interface.width_of(label);
        assert!(long > least && (word || long <= 160.0), "{label}: {long}");
        let of_the_long = Field::new(label, Switch::new(true, Sent::Rings)).named("long");
        let form = fields([harbour(), of_the_long]);
        let boxes = boxes_in(&form, least_beside(), 400.0);
        let [short, control] =
            ["Harbour/control", "long/control"].map(|control| named(&boxes, control));
        assert_eq!(control.x, short.x, "{label}");
        assert_eq!(named(&boxes, "long").height, 2.0 * line, "{label}");
        assert_eq!(mistakes_in(form), [], "{label}");
    }
}

// What stands in a field is used as anywhere, with the label beside it and above it: a press
// opens what a dropdown or a menu button has, and turns a switch.
#[test]
fn a_control_in_a_field_is_used() {
    let form = || {
        let sort = Menu::new().item(MenuItem::new("By tide", Sent::Warns(9)));
        let sort = MenuButton::new(ButtonLook::Tertiary, "Sort").opens(sort);
        fields([bell(), warning(), Field::new("Order", sort)])
    };
    let view = || -> Element<'static, Sent> { stages([] as [Part<'_, Sent>; 0], form()).into() };
    for wide in [500.0, 200.0] {
        let mut window = Mounted::new(Size::new(wide, 400.0));
        window.frame(&view, Instant::now());
        let boxes = {
            let _window = crate::window::Context::default().enter();
            boxes_in(&form(), wide, 400.0)
        };
        let mut press = |at: Point| window.press(&view, at, mouse::Button::Left);
        let control = |name: &str| named(&boxes, &format!("{name}/control"));
        let bell = control("Bell");
        let on_the_switch = Point::new(bell.x + 10.0, bell.center_y());
        assert_eq!(press(on_the_switch), [Sent::Rings(false)], "{wide}");
        for (name, row, sends) in [
            ("Warn before", "2 hours", Sent::Warns(2)),
            ("Order", "By tide", Sent::Warns(9)),
        ] {
            window.press(&view, control(name).center(), mouse::Button::Left);
            let row = window.menu_row(row).expect("a press opens it");
            let sent = window.press(&view, row.center(), mouse::Button::Left);
            assert_eq!(sent, [sends], "{name} at {wide}");
        }
    }
}

// A field is as long as what it holds, and its box is still the entry's.
#[test]
fn a_control_is_no_longer_than_was_said() {
    let short = entry(kept(ShortTextBox::starting_with("elm")))
        .caps_at(measures::ENTRY)
        .named("box");
    let short = Field::new("Harbour", short).named("one");
    let form = column(Kind::RowList, [short.into_part()]);
    for wide in [500.0, 200.0] {
        let control = named(&boxes_in(&form, wide, 400.0), "one/box");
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

// A person types into the second field while the window is made narrower, a problem comes,
// and the field before theirs goes. They notice nothing of it.
#[test]
fn typing_goes_on_as_the_form_changes_round_it() {
    let typed = Rc::new(RefCell::new(ShortTextBox::<()>::starting_with("elm")));
    let (problem, first) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(true)));
    let view = {
        let (typed, problem, first) = (typed.clone(), problem.clone(), first.clone());
        move || -> Element<'static, Sent> {
            let now = kept(typed.borrow().as_it_is());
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
    // Before what is there, so a caret that is lost is seen
    window.send(&view, &[key_down(key::Named::Home)]);
    types(&mut window, 'a');
    window.resize(Size::new(200.0, 300.0));
    types(&mut window, 'b');
    problem.set(Some("No such tree"));
    types(&mut window, 'c');
    first.set(false);
    window.frame(&view, Instant::now());
    types(&mut window, 'd');
    window.resize(Size::new(400.0, 300.0));
    types(&mut window, 'e');
    assert_eq!(typed.borrow().value(), "abcdeelm");
}

// The focus comes to an entry once, however its form is arranged after that, and goes once.
#[test]
fn the_focus_is_told_once_over_every_arrangement() {
    let view = || -> Element<'static, Sent> {
        let harbour = entry(kept(ShortTextBox::starting_with("elm")));
        let harbour = harbour.on_focus(Sent::Came).on_unfocus(Sent::Went);
        let form = fields([Field::new("Harbour", harbour)]);
        stages([] as [Part<'_, Sent>; 0], form).into()
    };
    let in_the_box = Point::new(390.0, 16.0);
    let mut window = Mounted::new(Size::new(400.0, 300.0));
    let mut sent = window.frame(&view, Instant::now());
    sent.extend(window.press(&view, in_the_box, mouse::Button::Left));
    for wide in [200.0, 400.0, 200.0, 400.0] {
        window.resize(Size::new(wide, 300.0));
        sent.extend(window.frame(&view, Instant::now()));
        sent.extend(window.frame(&view, Instant::now()));
    }
    sent.extend(window.press(&view, Point::new(390.0, 250.0), mouse::Button::Left));
    sent.extend(window.frame(&view, Instant::now()));
    sent.retain(|sent| matches!(sent, Sent::Came | Sent::Went));
    assert_eq!(sent, [Sent::Came, Sent::Went]);
}

/// A window with a form of so many fields that are all called "Password", and which of them
/// it has now
struct Alike {
    window: Mounted,
    has: Rc<RefCell<Vec<usize>>>,
}

impl Alike {
    fn new(fields: usize) -> Self {
        let mut alike = Self {
            window: Mounted::new(Size::new(400.0, 300.0)),
            has: Rc::new(RefCell::new((0..fields).collect())),
        };
        alike.frame();
        alike
    }

    fn view(&self) -> impl Fn() -> Element<'static, Sent> + 'static {
        let has = self.has.clone();
        move || {
            let field = |&number: &usize| {
                let does = move |action| Sent::Into(number, action);
                let typed = kept(ShortTextBox::new());
                Field::new("Password", TextEntry::new(typed, does))
            };
            let form = fields(has.borrow().iter().map(field).collect::<Vec<_>>());
            stages([] as [Part<'_, Sent>; 0], form).into()
        }
    }

    fn frame(&mut self) {
        self.window.frame(&self.view(), Instant::now());
    }

    /// Press in the box that is so far down
    fn press(&mut self, at: usize) {
        let down = at as f32 * (control_height() + SPACE_M) + 16.0;
        let at = Point::new(390.0, down);
        self.window.press(&self.view(), at, mouse::Button::Left);
    }

    /// The boxes that a letter goes into, typed twice, with a frame after each
    fn types(&mut self) -> Vec<usize> {
        let mut into = Vec::new();
        for letter in ['a', 'b'] {
            for sent in self.window.send(&self.view(), &[typing(letter)]) {
                let Sent::Into(number, _) = sent else {
                    panic!("{sent:?}");
                };
                into.push(number);
            }
            self.frame();
        }
        into
    }
}

// In a release build the state of one of two fields of one name never reaches the other: a
// person types into either, and where the one that they type into goes, or anything else about
// the two changes, what they type goes into no other.
#[test]
fn what_is_typed_into_one_of_two_alike_reaches_no_other() {
    crate::layout::alike::expect();
    for fields in [2, 3] {
        for at in 0..fields {
            let mut form = Alike::new(fields);
            form.press(at);
            assert_eq!(form.types(), [at, at], "{fields}");
            form.has.borrow_mut().remove(at);
            form.frame();
            assert_eq!(form.types(), [0; 0], "{at} of {fields} went");
        }
        // Another comes before them all
        let mut form = Alike::new(fields);
        form.press(1);
        form.has.borrow_mut().insert(0, 9);
        form.frame();
        assert_eq!(form.types(), [0; 0], "{fields}");
        // They are arranged the other way
        let mut form = Alike::new(fields);
        form.press(1);
        form.window.resize(Size::new(200.0, 300.0));
        form.frame();
        assert_eq!(form.types(), [0; 0], "{fields}");
    }
}

// A development build says which name it is, when the form is shown. Asking what is wrong with
// it does not stop at it.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "2 parts are named \"Password\" in one holder")]
fn a_development_build_stops_at_two_alike() {
    Alike::new(2);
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

// A field's problem would mark both of two boxes, and so would its label name both.
#[test]
fn two_entries_in_one_field_are_reported() {
    let entry = || entry(kept(ShortTextBox::new())).into_part();
    let path = |parts: Vec<Part<'static, Sent>>| {
        fields([Field::new("From", row(Kind::GroupRelated, parts)), bell()])
    };
    let found = mistakes_in(path(vec![entry(), entry(), entry()]));
    let [(_, Mistake::TwoEntriesInAField)] = found.as_slice() else {
        panic!("one mistake: {found:?}");
    };
    let switch = || Switch::new(true, Sent::Rings).into_part();
    assert_eq!(mistakes_in(path(vec![entry(), switch()])), []);
    // Two fields have one each
    assert_eq!(
        mistakes_in(fields([harbour(), harbour().named("other")])),
        []
    );
    // One that comes after a field is not in it
    let loose = TextEntry::new(kept(ShortTextBox::new()), Sent::Typed).called("Loose");
    let after = column(
        Kind::GroupSeparate,
        [fields([harbour()]), loose.into_part().named("loose")],
    );
    assert_eq!(mistakes_in(after), []);
}

/// What `form` tells assistive technology: each node's name or words, its
/// description, and whether what is in it is wrong
#[cfg(feature = "a11y")]
fn told(form: Part<'static, Sent>) -> Vec<(String, String, bool)> {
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
                node.invalid().is_some(),
            )
        })
        .collect()
}

// The control is called by its label and described by the line under it, a problem or what
// helps. The line is read where it stands too.
#[cfg(feature = "a11y")]
#[test]
fn a_label_and_a_line_belong_to_their_control() {
    let harbour = harbour().helper("On the chart");
    let said = told(fields([
        harbour.problem(Some("No such tree")),
        bell().helper("At high tide"),
    ]));
    let one = |words: &str, more: &str| (words.to_owned(), more.to_owned(), false);
    let mut entry = one("Harbour", "No such tree");
    entry.2 = true;
    for told in [
        one("Harbour", ""),
        entry,
        one("No such tree", ""),
        one("Bell", ""),
        one("Bell", "At high tide"),
        one("At high tide", ""),
    ] {
        assert_eq!(
            said.iter().filter(|said| **said == told).count(),
            1,
            "{said:?}"
        );
    }
    assert!(said.iter().all(|(is, ..)| is != "On the chart"), "{said:?}");
}

// A person who writes a form can say any word on the entry, or stand a button beside it: the
// field's problem marks the box, and the box alone.
#[cfg(feature = "a11y")]
#[test]
fn a_problem_marks_the_entry_whatever_was_said_of_it() {
    use crate::view::{ActionButton, Status};
    let entry = || entry(kept(ShortTextBox::starting_with("elm")));
    let change = || ActionButton::secondary("Change", Sent::Rings(true)).into_part();
    let controls: [Part<'static, Sent>; 6] = [
        entry().into(),
        entry().named("path"),
        entry().caps_at(measures::ENTRY),
        entry().called("Its folder"),
        entry().status(Status::success("Found")).into(),
        row(Kind::GroupRelated, [entry().named("path"), change()]),
    ];
    for (at, control) in controls.into_iter().enumerate() {
        for problem in [Some("No such tree"), None] {
            let form = fields([Field::new("Folder", control.clone()).problem(problem)]);
            let marked: Vec<_> = told(form).into_iter().filter(|(.., bad)| *bad).collect();
            assert_eq!(
                marked.len(),
                usize::from(problem.is_some()),
                "{at}: {marked:?}"
            );
            assert!(
                marked
                    .iter()
                    .all(|(_, more, _)| more.ends_with("No such tree"))
            );
        }
    }
}
