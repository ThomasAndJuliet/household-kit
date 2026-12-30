// SPDX-License-Identifier: GPL-3.0-only

//! What belongs to a setting: what stands under its row (`SettingRow::under`),
//! and the settings it discloses (`SettingsSection::inner`).

use super::filter::Filter;
use super::tests::reset_words;
use super::*;
use crate::spacing::control_height;
use crate::test_renderer::renderer;
use crate::view::choice::numbered;
use crate::view::part_tests::{block, named, round_the_picture};
use crate::view::{Disclosure, DisclosureWords, Dropdown, View, stages};
use crate::window::fixture::Mounted;
use cosmic::iced::{Rectangle, Size, mouse};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Open(bool),
    Paper(usize),
    Reset,
}

fn alone(section: SettingsSection<'static, Sent>) -> View<'static, Sent> {
    stages(Vec::<Part<'static, Sent>>::new(), Part::from(section))
}

fn boxes(section: SettingsSection<'static, Sent>, wide: f32) -> Vec<(String, Rectangle)> {
    (alone(section).shown(&renderer(), Size::new(wide, 2000.0))).boxes()
}

/// A setting with a preview, so that its row has every stage
fn folders() -> SettingRow<'static, Sent> {
    let paper = Dropdown::new(numbered(["Plain", "Lined"]), &0, Sent::Paper);
    SettingRow::new("Folders of the harbour", paper)
        .description("Where the charts are read from.")
        .preview(block(90.0, 40.0))
}

/// A card of `row`, `sheets/card/folders`, and one more under it
fn card(row: SettingRow<'static, Sent>) -> SettingsSection<'static, Sent> {
    let next = SettingRow::new("Pine", block(52.0, 26.0));
    SettingsSection::new("sheets", "Sheets").rows([("folders", row), ("next", next)])
}

fn at<'b>(boxes: &'b [(String, Rectangle)], row: &str) -> Vec<(&'b str, Rectangle)> {
    let row = format!("sheets/card/{row}/");
    (boxes.iter())
        .filter_map(|(path, at)| Some((path.strip_prefix(&row)?, *at)))
        .collect()
}

// What stands under a row moves nothing of it, at any width and in any stage,
// however large it is. It begins one indent in, a related thing's gap under the
// row, and ends where the row does. What needs more room than that scrolls by
// itself, and the row is in the stage it was in.
#[test]
fn what_is_under_a_row_moves_nothing_of_it() {
    for room in (200..=900_u16).map(f32::from) {
        let without = boxes(card(folders()), room);
        // Narrower than its label's floor the section scrolls sideways
        let wide = room.max(48.0 + 160.0);
        let of = at(&without, "folders");
        for (part, high) in [
            (block(40.0, 30.0), 30.0),
            (block(40.0, 300.0), 300.0),
            (block(1000.0, 30.0), 30.0 + 8.0 + 2.0),
        ] {
            let with = boxes(card(folders().under(part)), room);
            let mut parts = at(&with, "folders");
            let under = parts.iter().position(|(name, _)| *name == "under");
            let (_, under) = parts.remove(under.expect("it is there"));
            assert_eq!(parts, of, "{room}");
            let row = named(&without, "sheets/card/folders");
            assert_eq!(under.x, 24.0 + 24.0);
            assert_eq!(under.width, wide - 48.0 - 24.0);
            assert_eq!(under.y, row.y + row.height + 4.0);
            assert_eq!(under.height, high, "{room}");
            let item = named(&with, "sheets/card/folders");
            assert_eq!(item.y + item.height, under.y + under.height + 8.0);
        }
    }
}

// Nor in a row that is lower than its least height, whose label and control stand
// in the middle of that: they stay there. In a card and in a panel.
#[test]
fn what_is_under_a_low_row_moves_nothing_of_it() {
    for place in [Place::Card, Place::Panel] {
        let of = |under: bool| {
            let row = SettingRow::<Sent>::new("Elm", block(52.0, 26.0));
            let row = if under {
                row.under(block(40.0, 30.0))
            } else {
                row
            };
            let row = row.in_place(place, InItsCard::default()).named("row");
            crate::view::part_tests::boxes_in(&row, 500.0, 400.0)
        };
        let (without, with) = (of(false), of(true));
        for part in ["row/label", "row/control"] {
            assert_eq!(named(&with, part), named(&without, part), "{place:?}");
        }
        let (row, under) = (named(&without, "row"), named(&with, "row/under"));
        assert_eq!(under.y, row.height + 4.0, "{place:?}");
        let whole = named(&with, "row");
        let inset = place.kind().inset();
        assert_eq!(whole.height, under.y + under.height + inset.bottom);
        assert_eq!(under.x, inset.left + Kind::Indented.inset().left);
        assert_eq!(under.x + under.width, 500.0 - inset.right);
    }
}

// The label of a setting that belongs to another comes down to what the
// narrowest card leaves it.
#[test]
fn an_inner_settings_row_fits_the_narrowest_card() {
    let (row, set_in) = (Kind::SettingRow.inset(), Kind::Indented.inset());
    let label = page::measures::INNER_LABEL.pixels();
    assert_eq!(set_in.left + row.left + label + row.right, 200.0);
}

// Something with nothing in it takes no room; and the control keeps what it has
// open as what is under its row comes and goes.
#[test]
fn an_open_list_stays_as_what_is_under_the_row_comes_and_goes() {
    let nothing = || column(Kind::RowList, []);
    let row = |there: bool| {
        let line = there.then(|| block(80.0, 20.0).into());
        folders().under(column(Kind::RowList, line))
    };
    let without = boxes(card(folders()), 700.0);
    assert_eq!(boxes(card(folders().under(nothing())), 700.0), without);
    let there = move || alone(card(row(true))).into();
    let gone = move || alone(card(row(false))).into();
    let mut window = Mounted::new(Size::new(700.0, 400.0));
    window.frame(&gone, Instant::now());
    let control = named(&without, "sheets/card/folders/control");
    window.press(&gone, control.center(), mouse::Button::Left);
    let open = window.open_menu();
    assert!(open.is_some());
    for view in [&there as &dyn Fn() -> Element<'static, Sent>, &gone] {
        window.frame(view, Instant::now());
        assert_eq!(window.open_menu(), open);
        assert!(window.menu_row("Lined").is_some());
    }
}

fn words() -> DisclosureWords {
    DisclosureWords {
        show_details: "Show details".to_owned(),
        hide_details: "Hide details".to_owned(),
    }
}

/// A section whose setting `size` discloses two others
fn sizes(open: bool) -> SettingsSection<'static, Sent> {
    let paper = Dropdown::new(numbered(["Plain", "Lined"]), &0, Sent::Paper);
    let more = Disclosure::new(open, Sent::Open, &words());
    let control = row(Kind::GroupRelated, [paper.named("paper"), more.into()]);
    let inner = |title, changed| {
        SettingRow::new(title, block(140.0, 32.0)).changed(changed, Sent::Reset, &reset_words())
    };
    SettingsSection::new("sheets", "Sheets")
        .rows([
            ("before", SettingRow::new("Elm", block(52.0, 26.0))),
            ("size", SettingRow::new("Size of the text", control)),
        ])
        .inner(
            open,
            [
                ("notes", inner("Tides in the notes", false)),
                ("captions", inner("Harbour captions", true)),
            ],
        )
        .rows([("after", SettingRow::new("Pine", block(52.0, 26.0)))])
}

fn items(section: SettingsSection<'static, Sent>) -> Vec<Name> {
    let shown = section.items.into_iter().filter(|item| !item.is_hidden);
    shown.map(|item| item.id).collect()
}

// Opening a setting moves nothing of its own row, nor of what is before it, at
// any width.
#[test]
fn a_press_of_a_disclosure_moves_nothing_of_its_row() {
    for wide in (200..=900_u16).map(f32::from) {
        let [closed, open] = [false, true].map(|open| boxes(sizes(open), wide));
        for row in ["before", "size"] {
            assert_eq!(at(&closed, row), at(&open, row), "{wide}");
            let path = format!("sheets/card/{row}");
            assert_eq!(named(&closed, &path), named(&open, &path), "{wide}");
        }
    }
}

// The settings of a setting are items of the card, there while it is open, one
// indent in and as wide as the card. Their controls stand in the card's one
// line at the right.
#[test]
fn inner_settings_are_items_one_indent_in() {
    let all = ["before", "size", "notes", "captions", "after"].map(Name::from);
    assert_eq!(items(sizes(true)), all);
    assert_eq!(
        items(sizes(false)),
        ["before", "size", "after"].map(Name::from)
    );
    let boxes = boxes(sizes(true), 700.0);
    let part = |path: &str| named(&boxes, &format!("sheets/card/{path}"));
    let right = |at: Rectangle| at.x + at.width;
    for id in ["notes", "captions"] {
        assert_eq!((part(id).x, part(id).width), (0.0, 700.0));
        let label = part(&format!("{id}/label"));
        assert_eq!(label.x, part("size/label").x + 24.0);
        let control = part(&format!("{id}/control"));
        // That row's control ends with a picture, whose box goes on past it
        let picture = right(part("size/control")) - round_the_picture(control_height());
        assert_eq!(right(control), picture);
    }
}

// While it is closed a search finds one of them, and "Show changed only" shows the
// one that is changed; and each of these leaves the others out, and shows the
// setting that the one belongs to over it.
#[test]
fn a_closed_settings_are_found_by_a_search_and_a_filter() {
    let shown = |filter: Filter| items(sizes(false).filtered(&filter));
    let searched = Filter {
        words: SearchWords::typed("tides"),
        ..Filter::default()
    };
    assert_eq!(shown(searched), ["size", "notes"].map(Name::from));
    let changed = Filter {
        changed_only: Some([].into()),
        ..Filter::default()
    };
    assert_eq!(shown(changed), ["size", "captions"].map(Name::from));
    let closed = ["before", "size", "after"].map(Name::from);
    assert_eq!(shown(Filter::default()), closed);
}

// The setting shown over one that was found is marked only where it was found
// itself; and it is there for no other setting's sake, nor where nothing is
// found.
#[test]
fn the_setting_over_one_that_was_found_is_not_marked() {
    let found = |words: &str| -> Vec<(Name, bool)> {
        let filter = Filter {
            words: SearchWords::typed(words),
            ..Filter::default()
        };
        let section = sizes(false).filtered(&filter);
        let shown = section.items.into_iter().filter(|item| !item.is_hidden);
        shown
            .map(|item| match item.holds {
                Holds::Row(row) => (item.id, !row.words.is_empty()),
                Holds::Other { .. } => (item.id, false),
            })
            .collect()
    };
    let is = |shown: &[(&'static str, bool)]| -> Vec<(Name, bool)> {
        let named = |(id, marked): &(&'static str, bool)| (Name::from(*id), *marked);
        shown.iter().map(named).collect()
    };
    assert_eq!(found("tides"), is(&[("size", false), ("notes", true)]));
    assert_eq!(found("text"), is(&[("size", true)]));
    assert_eq!(found("the"), is(&[("size", true), ("notes", true)]));
    assert_eq!(found("elm"), is(&[("before", true)]));
    assert_eq!(found("zebra"), []);
}

// What has the focus in the row keeps it as the setting is opened, and so the
// next press closes it.
#[test]
fn the_disclosure_keeps_the_focus() {
    use cosmic::iced::keyboard::key::Named::Enter;
    let closed = || alone(sizes(false)).into();
    let open = || alone(sizes(true)).into();
    let mut window = Mounted::new(Size::new(700.0, 400.0));
    window.frame(&closed, Instant::now());
    // The dropdown, then the disclosure
    window.tab(&closed, false);
    let more = window.tab(&closed, false);
    assert_eq!(window.key(&closed, Enter), [Sent::Open(true)]);
    window.frame(&open, Instant::now());
    assert_eq!(window.focused(&open), more);
    assert_eq!(window.key(&open, Enter), [Sent::Open(false)]);
}

// Beside the label a control that grows has the width it prefers, and under it
// the row's. The label takes the rest.
#[test]
fn a_control_that_grows_has_its_own_width_beside_the_label() {
    let field = || block(120.0, 32.0).grows();
    let of = |row: SettingRow<'static, Sent>, wide| {
        let boxes = boxes(card(row), wide);
        let part = |name: &str| named(&boxes, &format!("sheets/card/folders/{name}"));
        (part("label"), part("control"))
    };
    let shared = |row: SettingRow<'static, Sent>| {
        let words = super::shared_tests::shared_words();
        row.shared(false, |_| Sent::Reset, &words)
    };
    let title = "Where the charts of the harbour are read from";
    for row in [
        SettingRow::new(title, field()),
        shared(SettingRow::new(title, field())),
    ] {
        let (label, control) = of(row, 700.0);
        assert_eq!(control.width, 120.0);
        assert!(label.width > 160.0);
    }
    let (label, control) = of(SettingRow::new(title, field()), 240.0);
    assert!(control.y > label.y);
    assert_eq!(control.width, 240.0 - 48.0);
    let (_, control) = of(shared(SettingRow::new(title, field())), 260.0);
    assert_eq!(
        control.width,
        260.0 - 48.0 - 24.0 - 16.0,
        "the chain's picture"
    );
}

// The control of a row is called by its title to assistive technology, in every
// stage, unless it was called something already; one that has words of its own
// goes by those. Nothing else is told the title but the title itself, and the
// value of a slider is told once.
#[cfg(feature = "a11y")]
#[test]
fn a_rows_control_is_called_by_its_title() {
    use crate::view::{Slider, Switch};
    use iced_accessibility::accesskit::Role;
    let rows = || {
        let paper = || Dropdown::new(numbered(["Plain", "Lined"]), &1, Sent::Paper);
        let more = Disclosure::new(false, Sent::Open, &words());
        let depth = Slider::new(0..=10, 1, 7, |_| Sent::Reset).says(|value| format!("{value} m"));
        let own = Switch::new(true, |_| Sent::Reset).called("Ring the bells at night");
        let pair = row(
            Kind::GroupRelated,
            [paper().called("Paper of the notes"), paper().into()],
        );
        [
            ("Bells", Switch::new(true, |_| Sent::Reset).into()),
            ("Paper", paper().into()),
            ("Details", more.into()),
            ("Depth", depth.into()),
            ("Night", own),
            ("Papers", pair),
        ]
        .map(|(title, control): (&'static str, Part<'static, Sent>)| {
            (title, SettingRow::new(title, control))
        })
    };
    for wide in [700.0, 260.0, 90.0] {
        let section = SettingsSection::new("sheets", "Sheets").rows(rows());
        let told = crate::view::part_tests::told(&section.into(), Size::new(wide, 900.0));
        let called = |words: &str| -> Vec<Role> {
            let nodes = told.iter().filter(|node| node.label() == Some(words));
            let mut roles: Vec<_> = nodes.map(|node| node.role()).collect();
            // The title first: what is in a scroller, as the label is in the
            // narrowest room, is after everything else in `told`
            roles.sort_by_key(|role| *role != Role::Paragraph);
            roles
        };
        let title = Role::Paragraph;
        assert_eq!(called("Bells"), [title, Role::Switch], "{wide}");
        assert_eq!(called("Paper"), [title, Role::ComboBox], "{wide}");
        assert_eq!(called("Depth"), [title, Role::Slider], "{wide}");
        for (own, words, role) in [
            ("Details", "Show details", Role::Button),
            ("Night", "Ring the bells at night", Role::Switch),
        ] {
            assert_eq!(called(own), [title], "{wide}");
            assert_eq!(called(words), [role], "{wide}");
        }
        assert_eq!(called("Paper of the notes"), [Role::ComboBox], "{wide}");
        assert_eq!(called("Papers"), [title, Role::ComboBox], "{wide}");
        assert_eq!(called("7 m"), [], "{wide}");
        let values = told.iter().filter(|node| node.value() == Some("7 m"));
        assert_eq!(values.count(), 1, "{wide}");
        let paper = told.iter().find(|node| node.role() == Role::ComboBox);
        assert_eq!(paper.and_then(|node| node.value()), Some("Lined"));
        // The chevron is a picture of what the button says, and is not told.
        assert!(told.iter().all(|node| node.role() != Role::Image));
    }
}
