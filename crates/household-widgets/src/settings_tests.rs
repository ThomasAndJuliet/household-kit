// SPDX-License-Identifier: GPL-3.0-only

//! The Settings components (`settings.rs`): the row's three stages in a
//! card and in a panel, its least height, and a section's heading, card
//! and items. Every box is read by name from what a view showed.

use super::*;
use crate::ShortTextBox;
use crate::short_text_box::Action;
use crate::test_renderer::renderer;
use crate::view::TextEntry;
use crate::view::part_tests::{block, boxes_in, named};
use crate::view::surface_tests::{Picture, bytes, drawn, same};
use crate::view::{Made, Stage, View, Width, stages};
use crate::window::fixture::{Mounted, key_down, typing};
use cosmic::Element;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Point, Rectangle, Size, mouse};
use std::cell::RefCell;
use std::time::Instant;

/// The two places a row is in: a card, and a panel.
const PLACES: [Place; 2] = [Place::Card, Place::Panel];

/// A row with a title and a description and a control `control` wide and
/// 32 high, in `place`.
fn row_in(place: Place, control: f32) -> Part<'static, ()> {
    SettingRow::new("Reading column", block(control, 32.0))
        .description("How wide the text of a conversation is.")
        .in_place(place, InItsCard::default())
}

// How a text that wraps shares width is said once (`Width::wrapping_text`:
// it grows, and is squeezed no further than the label floor), and a
// label and a section's heading both say that. A row says nothing of its
// label's width: the label's own answer stands, as the words kept for the
// row's label show. A label on one line is another thing, and fixed.
#[test]
fn a_label_and_a_heading_share_one_statement_of_how_a_wrapping_text_shares() {
    let rule = Width::wrapping_text();
    assert_eq!(rule, Width::shrinks_to(measures::LABEL).and_grows());
    assert_eq!(Leaf::<()>::width(&Label::new("Theme")), rule);
    assert_eq!(
        Leaf::<()>::width(&Text::new(TextStyle::SectionHeading, "Appearance")),
        rule
    );
    assert_eq!(
        Leaf::<()>::width(&Label::new("Theme").one_line()),
        Width::Fixed
    );
    let row: Part<'static, ()> = row_in(Place::Card, 220.0).named("row");
    let shown = stages(Vec::<Part<'static, ()>>::new(), row)
        .shown(&crate::test_renderer::renderer(), Size::new(700.0, 2000.0));
    let parts = shown.parts();
    let label = parts.iter().find(|part| part.path == "row/label");
    assert_eq!(label.map(|label| label.words.width), Some(Some(rule)));
}

// A row's place is one of two, as the specification's `Place` has it, and
// each has its row kind in the table of spaces. The place is a type, so
// nothing can put a row in a kind that is no row's: a page's, a card's.
#[test]
fn a_rows_place_is_a_card_or_a_panel_and_has_its_row_kind() {
    assert_eq!(Place::Card.kind(), Kind::SettingRow);
    assert_eq!(Place::Panel.kind(), Kind::PanelSettingRow);
    assert_eq!(Place::named("Card"), Some(Place::Card));
    assert_eq!(Place::named("Panel"), Some(Place::Panel));
    assert_eq!(Place::named("Page"), None);
    // The place gives the row its kind, in each of its stages.
    for place in PLACES {
        let row: Part<'static, ()> = row_in(place, 220.0).named("row");
        for width in [700.0, 300.0, 250.0] {
            let found = boxes_in(&row, width, 2000.0);
            assert_eq!(
                named(&found, "row/label").x,
                place.kind().inset().left,
                "{place:?} in {width}"
            );
        }
    }
}

// The row's three stages, by the room it is given: beside, under, and
// under with the control scrolling sideways. In each it is a container of
// its place's kind: the kind's inset at each side, and the kind's gap
// between the label and the control.
#[test]
fn the_setting_row_has_three_stages_in_a_card_and_in_a_panel() {
    for place in PLACES {
        let kind = place.kind();
        let (gap, inset) = (kind.gap(), kind.inset());
        let sides = inset.left + inset.right;
        let at = |width: f32| {
            let found = boxes_in(&row_in(place, 220.0), width, 2000.0);
            (named(&found, "label"), named(&found, "control"))
        };
        // Beside: the label has what the control leaves, down to its floor.
        let (label, control) = at(700.0);
        assert_eq!(label.x, inset.left, "{place:?}");
        assert_eq!(label.width, 700.0 - sides - gap - 220.0, "{place:?}");
        assert_eq!(control.x, 700.0 - inset.right - 220.0, "{place:?}");
        let beside = sides + 160.0 + gap + 220.0;
        let (label, control) = at(beside);
        assert_eq!(label.width, 160.0, "{place:?}");
        assert_eq!(control.x, inset.left + 160.0 + gap, "{place:?}");
        // Under: a pixel less and the control is under the label, whole,
        // the kind's gap below it.
        let (label, control) = at(beside - 1.0);
        assert_eq!(control.x, inset.left, "{place:?}");
        assert_eq!(control.y, label.y + label.height + gap, "{place:?}");
        assert_eq!(control.width, 220.0, "{place:?}");
        let (_, control) = at(sides + 220.0);
        assert_eq!(control.width, 220.0, "{place:?}");
        // Last: narrower than the control, which scrolls sideways: the
        // part named is the strip, which has the row's width.
        let (label, control) = at(sides + 219.0);
        assert!(control.y >= label.y + label.height, "{place:?}");
        assert_eq!((control.x, control.width), (inset.left, 219.0), "{place:?}");
        let (label, control) = at(sides + 170.0);
        assert_eq!(label.width, 170.0, "{place:?}");
        assert_eq!(control.width, 170.0, "{place:?}");
    }
    // The two places differ by their side room alone: 24 in a card, 8 in
    // a panel.
    assert_eq!(Kind::SettingRow.inset().left, 24.0);
    assert_eq!(Kind::PanelSettingRow.inset().left, 8.0);
}

// The test a component with an own root owes (`view::own_root`): each
// stage of the setting row's list is chosen for some content in some
// room. A control wider than the label's floor (a dropdown of 220) uses
// all three. A switch, narrower than that floor, never uses the last: the
// row cannot be narrower than its label, and there the switch still fits
// whole.
#[test]
fn every_stage_of_the_setting_row_is_chosen_for_some_content() {
    for place in PLACES {
        let used = |control: f32| stages_used(place, &|| row_in(place, control));
        assert_eq!(used(220.0), [Some(0), Some(1), Some(2)], "{place:?}");
        assert_eq!(used(52.0), [Some(0), Some(1)], "{place:?}");
    }
}

/// A row with a title and a description, a sample 180 by 106 as its
/// preview and a control `control` wide and 26 high, in `place`.
fn row_with_a_preview(place: Place, control: f32) -> Part<'static, ()> {
    SettingRow::new("Thicken text", block(control, 26.0))
        .description("Draw normal text in semibold.")
        .preview(block(180.0, 106.0))
        .in_place(place, InItsCard::default())
}

// A row with a preview has four stages, by the room it is given: the
// label, the preview and the control beside one another, in that order,
// so the control is at the right edge as in every other row of the card;
// the preview under the row; the three one under another; and those with
// the control and the preview each in a strip of its own that scrolls
// sideways. In each it is a container of its place's kind, and the gaps
// are the kind's.
#[test]
fn a_row_with_a_preview_has_four_stages_in_a_card_and_in_a_panel() {
    for place in PLACES {
        let kind = place.kind();
        let (gap, inset) = (kind.gap(), kind.inset());
        let sides = inset.left + inset.right;
        let at = |width: f32| {
            let found = boxes_in(&row_with_a_preview(place, 52.0), width, 2000.0);
            (
                named(&found, "label"),
                named(&found, "preview"),
                named(&found, "control"),
            )
        };
        let middle = |of: Rectangle| of.y + of.height / 2.0;
        // 1. Beside: label, preview, control. The label has what the two
        // leave, down to its floor.
        let (label, preview, control) = at(700.0);
        assert_eq!(label.x, inset.left, "{place:?}");
        assert_eq!(label.width, 700.0 - sides - 2.0 * gap - 180.0 - 52.0);
        assert_eq!(preview.x, label.x + label.width + gap, "{place:?}");
        assert_eq!(preview.size(), Size::new(180.0, 106.0), "{place:?}");
        assert_eq!(control.x, preview.x + 180.0 + gap, "{place:?}");
        assert_eq!(control.x + control.width, 700.0 - inset.right, "{place:?}");
        // Each is in the middle of the row's height, which is the
        // preview's and the inset.
        assert_eq!(preview.y, inset.top, "{place:?}");
        assert_eq!(middle(label), middle(preview), "{place:?}");
        assert_eq!(middle(control), middle(preview), "{place:?}");
        let beside = sides + 160.0 + gap + 180.0 + gap + 52.0;
        let (label, _, control) = at(beside);
        assert_eq!(label.width, 160.0, "{place:?}");
        assert_eq!(control.x + control.width, beside - inset.right, "{place:?}");
        // 2. A pixel less, and the preview is under the row: the label and
        // the control are a row still, the control at the right edge and
        // in the middle of the label's height, and the preview is under
        // them at the left, whole, the kind's gap below.
        let width = beside - 1.0;
        let (label, preview, control) = at(width);
        assert_eq!(label.x, inset.left, "{place:?}");
        assert_eq!(label.width, width - sides - gap - 52.0, "{place:?}");
        assert_eq!(control.x + control.width, width - inset.right, "{place:?}");
        assert_eq!(middle(control), middle(label), "{place:?}");
        assert_eq!(preview.x, inset.left, "{place:?}");
        assert_eq!(preview.y, label.y + label.height + gap, "{place:?}");
        assert_eq!(preview.size(), Size::new(180.0, 106.0), "{place:?}");
        let under = sides + 160.0 + gap + 52.0;
        let (label, preview, control) = at(under);
        assert_eq!(label.width, 160.0, "{place:?}");
        assert_eq!(control.x, inset.left + 160.0 + gap, "{place:?}");
        assert_eq!(preview.y, label.y + label.height + gap, "{place:?}");
        // 3. A pixel less: label, control, preview, one under another.
        let (label, preview, control) = at(under - 1.0);
        assert_eq!(control.x, inset.left, "{place:?}");
        assert_eq!(control.y, label.y + label.height + gap, "{place:?}");
        assert_eq!(control.width, 52.0, "{place:?}");
        assert_eq!(preview.x, inset.left, "{place:?}");
        assert_eq!(preview.y, control.y + control.height + gap, "{place:?}");
        assert_eq!(preview.width, 180.0, "{place:?}");
        let (_, preview, _) = at(sides + 180.0);
        assert_eq!(preview.width, 180.0, "{place:?}");
        // 4. Narrower than the preview: the control and the preview are
        // each in a strip that scrolls sideways, and the part named is
        // the strip, which has the row's width.
        let (label, preview, control) = at(sides + 179.0);
        assert_eq!(label.width, 179.0, "{place:?}");
        assert_eq!((control.x, control.width), (inset.left, 179.0), "{place:?}");
        assert_eq!(control.y, label.y + label.height + gap, "{place:?}");
        assert_eq!((preview.x, preview.width), (inset.left, 179.0), "{place:?}");
        assert_eq!(preview.y, control.y + control.height + gap, "{place:?}");
        // It has the room of its bar under the preview: it scrolls.
        let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
        assert_eq!(preview.height, 106.0 + bar, "{place:?}");
        assert_eq!(control.height, 26.0, "{place:?}");
    }
}

// A preview keeps its own width whatever part it is. A label that wraps
// would share the row's width with the setting's own label, and be squeezed
// to its floor beside it; as a preview it is as wide as its words in every
// stage but the last, and there it is whole in the strip it scrolls in.
#[test]
fn a_preview_that_is_a_text_that_wraps_is_not_squeezed() {
    const SAMPLE: &str = "The quick brown fox jumps over the lazy dog";
    let own = TextStyle::Interface.width_of(SAMPLE);
    assert!(own > 200.0, "wider than the label's floor: {own}");
    for place in PLACES {
        let inset = place.kind().inset();
        let sides = inset.left + inset.right;
        let row = || {
            SettingRow::new("Thicken text", block(52.0, 26.0))
                .description("Draw normal text in semibold.")
                .preview(Label::new(SAMPLE))
                .in_place(place, InItsCard::default())
        };
        let mut width = 900.0;
        while width >= sides + own {
            let preview = named(&boxes_in(&row(), width, 2000.0), "preview");
            assert!(
                (preview.width - own).abs() < 0.01,
                "{place:?} {width}: {preview:?} for {own}"
            );
            width -= 10.0;
        }
        // It is wider than the label's floor and the control together, so
        // one under another (the third) fits nowhere that the second does
        // not.
        assert_eq!(
            stages_used(place, &row),
            [Some(0), Some(1), Some(3)],
            "{place:?}"
        );
    }
}

/// The stages a row is in over the widths from its label's floor up, in
/// steps of 10: read from what the view showed of its own root.
fn stages_used(place: Place, row: &dyn Fn() -> Part<'static, ()>) -> Vec<Option<usize>> {
    let inset = place.kind().inset();
    let sides = inset.left + inset.right;
    let mut used: Vec<Option<usize>> = (0..=60)
        .map(|step| sides + 160.0 + 10.0 * step as f32)
        .map(|width| {
            let view = stages(Vec::<Stage<'static, ()>>::new(), row().named("row"));
            let shown = view.shown(&crate::test_renderer::renderer(), Size::new(width, 2000.0));
            let parts = shown.parts();
            let own: Vec<_> = parts.iter().filter(|part| part.path == "row").collect();
            assert_eq!(own.len(), 1, "{width}");
            assert_eq!(own[0].words.made, Made::OwnRoot);
            own[0].stage
        })
        .collect();
    used.sort_unstable();
    used.dedup();
    used
}

// The stages are one list. A row with a preview has four, and each is
// chosen in some room (the test a component with an own root owes); a row
// with no preview has the three it had and no other, whatever its
// control: the stage that puts the preview under the row is not in its
// list.
#[test]
fn a_row_has_four_stages_with_a_preview_and_three_without() {
    for place in PLACES {
        assert_eq!(
            stages_used(place, &|| row_with_a_preview(place, 52.0)),
            [Some(0), Some(1), Some(2), Some(3)],
            "{place:?}"
        );
        assert_eq!(
            stages_used(place, &|| row_in(place, 220.0)),
            [Some(0), Some(1), Some(2)],
            "{place:?}"
        );
    }
}

// What a row's parts are called, in every stage: `label`, `preview` and
// `control`, each directly under the row, so a link, a specification and
// a test find them at one path whatever the room. A line of the row that
// holds one part has that part's name: in the last stage `control` and
// `preview` are the strips the two scroll in, which have their places in
// the row. Nothing else of a row has a name.
#[test]
fn a_rows_parts_have_one_name_each_in_every_stage() {
    for place in PLACES {
        let inset = place.kind().inset();
        let sides = inset.left + inset.right;
        for (width, sideways) in [
            (700.0, false),
            (sides + 300.0, false),
            (sides + 200.0, false),
            (sides + 170.0, true),
        ] {
            let view = stages(
                Vec::<Stage<'static, ()>>::new(),
                row_with_a_preview(place, 52.0).named("row"),
            );
            let shown = view.shown(&crate::test_renderer::renderer(), Size::new(width, 2000.0));
            let parts = shown.parts();
            let mut names: Vec<_> = parts.iter().map(|part| part.path.as_str()).collect();
            names.sort_unstable();
            assert_eq!(
                names,
                ["row", "row/control", "row/label", "row/preview"],
                "{place:?} {width}"
            );
            for name in ["row/control", "row/preview"] {
                let made = parts
                    .iter()
                    .find(|part| part.path == name)
                    .map(|part| part.words.made);
                assert_eq!(
                    matches!(made, Some(Made::Sideways { .. })),
                    sideways,
                    "{name} in {place:?} {width}: {made:?}"
                );
            }
        }
    }
}

// A row is at least a control and its inset high, with its parts in the
// middle of that: a row of one line with a switch is 48 high at an
// interface size of 14, its label 14 down and its switch 11 down, as the
// row is drawn. A row with a description is as high as its label and the
// inset, 58. Its height is the same in a card and in a panel.
#[test]
fn a_row_of_one_line_is_a_control_and_its_inset_high() {
    for place in PLACES {
        let one_line: Part<'static, ()> = SettingRow::new("Density", block(52.0, 26.0))
            .in_place(place, InItsCard::default())
            .named("row");
        let found = boxes_in(&one_line, 600.0, 2000.0);
        let whole = named(&found, "row");
        assert_eq!((whole.width, whole.height), (600.0, 48.0), "{place:?}");
        let (label, control) = (named(&found, "row/label"), named(&found, "row/control"));
        assert_eq!((label.y, label.height), (14.0, 20.0), "{place:?}");
        assert_eq!((control.y, control.height), (11.0, 26.0), "{place:?}");
        let described: Part<'static, ()> = SettingRow::new("Theme", block(71.0, 26.0))
            .description("Light or dark, or as the system is.")
            .in_place(place, InItsCard::default())
            .named("row");
        let found = boxes_in(&described, 600.0, 2000.0);
        assert_eq!(named(&found, "row").height, 58.0, "{place:?}");
        let (label, control) = (named(&found, "row/label"), named(&found, "row/control"));
        assert_eq!((label.y, label.height), (8.0, 42.0), "{place:?}");
        // In the middle of the row's height.
        assert_eq!(control.y, 16.0, "{place:?}");
    }
}

/// A section of two rows and a part that is not a row.
fn section() -> Part<'static, ()> {
    SettingsSection::new("appearance", "Appearance")
        .rows([
            (
                "theme",
                SettingRow::new("Theme", block(71.0, 26.0))
                    .description("Light or dark, or as the system is."),
            ),
            ("density", SettingRow::new("Density", block(275.0, 26.0))),
        ])
        .part("about", ["Version"], block(100.0, 60.0).named("inside"))
        .into()
}

// A section is its heading, then its card, the section kind's gap under
// the heading. The card holds each item under the item's name, one under
// another with the line's width between them, and each in the card's row
// kind: a row lays its stages out in it, a part that is not a row is
// framed in it, and each is as wide as the card.
#[test]
fn a_section_is_a_heading_and_a_card_of_named_items() {
    let found = boxes_in(&section(), 642.0, 2000.0);
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "appearance",
            "appearance/card",
            "appearance/card/theme",
            "appearance/card/theme/label",
            "appearance/card/theme/control",
            "appearance/card/density",
            "appearance/card/density/label",
            "appearance/card/density/control",
            "appearance/card/about",
            "appearance/card/about/inside",
        ]
    );
    let at = |name: &str| named(&found, name);
    let whole = at("appearance");
    assert_eq!((whole.x, whole.y, whole.width), (0.0, 0.0, 642.0));
    // The heading is one line of the Section heading style, 22, and the
    // card is the section's gap under it: 30 from the section's top, as
    // drawn.
    let card = at("appearance/card");
    assert_eq!(TextStyle::SectionHeading.line(), 22.0);
    assert_eq!(Kind::SettingsSection.gap(), 8.0);
    assert_eq!((card.x, card.y, card.width), (0.0, 30.0, 642.0));
    assert_eq!(whole.height, card.y + card.height);
    // The items, a pixel apart: 58, 48, and the part with the row kind's
    // inset above and below it. Every item is the card's width.
    let (theme, density, about) = (
        at("appearance/card/theme"),
        at("appearance/card/density"),
        at("appearance/card/about"),
    );
    assert_eq!(
        theme,
        Rectangle::new(cosmic::iced::Point::new(0.0, 30.0), Size::new(642.0, 58.0))
    );
    assert_eq!(
        density,
        Rectangle::new(cosmic::iced::Point::new(0.0, 89.0), Size::new(642.0, 48.0))
    );
    // The part that is not a row is framed in the row kind: the inset
    // round it, in a box of the card's width, whatever the part's own
    // (`an_items_box_is_the_cards_width_whatever_it_holds`).
    assert_eq!(
        about,
        Rectangle::new(cosmic::iced::Point::new(0.0, 138.0), Size::new(642.0, 76.0))
    );
    assert_eq!(card.height, 58.0 + 1.0 + 48.0 + 1.0 + 76.0);
    // Every item has the same edge from the card: the row kind's inset.
    let inset = Kind::SettingRow.inset();
    assert_eq!(at("appearance/card/theme/label").x, inset.left);
    assert_eq!(at("appearance/card/density/label").x, inset.left);
    let inside = at("appearance/card/about/inside");
    assert_eq!((inside.x, inside.y), (inset.left, about.y + inset.top));
    let control = at("appearance/card/density/control");
    assert_eq!(control.x + control.width, 642.0 - inset.right);
}

// What each part of a section was made as, which is what a specification
// reads its kind from: the section and its card are columns of their
// kinds, a row is an own root that shows a container of the card's row
// kind in every stage, and a part that is not a row is a frame of it.
#[test]
fn a_sections_parts_have_the_settings_kinds() {
    for width in [642.0, 300.0, 120.0] {
        let view = stages(Vec::<Stage<'static, ()>>::new(), section());
        let shown = view.shown(&crate::test_renderer::renderer(), Size::new(width, 2000.0));
        let parts = shown.parts();
        let kind_of = |path: &str| {
            let found: Vec<_> = parts.iter().filter(|part| part.path == path).collect();
            assert_eq!(found.len(), 1, "{path} in {width}");
            (found[0].words.made, found[0].shows.kind())
        };
        let (made, kind) = kind_of("appearance");
        assert_eq!(kind, Some(Kind::SettingsSection), "{width}");
        assert_eq!(made.kind(), Some(Kind::SettingsSection), "{width}");
        assert_eq!(
            kind_of("appearance/card").1,
            Some(Kind::SettingsCard),
            "{width}"
        );
        for row in ["appearance/card/theme", "appearance/card/density"] {
            assert_eq!(
                kind_of(row),
                (Made::OwnRoot, Some(Kind::SettingRow)),
                "{row} in {width}"
            );
        }
        assert_eq!(
            kind_of("appearance/card/about").0,
            Made::Frame(Kind::SettingRow),
            "{width}"
        );
    }
}

// A section with no items is its heading alone: no card, and no gap
// under the heading.
#[test]
fn a_section_with_no_items_is_its_heading() {
    let empty: Part<'static, ()> = SettingsSection::new("empty", "Nothing here").into();
    let found = boxes_in(&empty, 400.0, 2000.0);
    assert_eq!(found.len(), 1);
    let whole = named(&found, "empty");
    assert_eq!((whole.width, whole.height), (400.0, 22.0));
}

// An item's box is the card's width, whatever the item holds: the card
// draws across an item from side to side (the line under it, and the
// highlight of the item a link opened at), so the item's box must reach
// the card's sides. A part 100 wide that does not grow stands in the
// item's inset, at the card's left, in a box as wide as the card; so does
// one that is centred, in the middle of it; and a row is as wide as the
// card as before.
#[test]
fn an_items_box_is_the_cards_width_whatever_it_holds() {
    for width in [642.0, 400.0, 250.0] {
        let found = boxes_in(&section(), width, 2000.0);
        let card = named(&found, "appearance/card");
        assert_eq!((card.x, card.width), (0.0, width));
        for item in ["theme", "density", "about"] {
            let item = named(&found, &format!("appearance/card/{item}"));
            assert_eq!((item.x, item.width), (0.0, width), "in {width}");
        }
        let inset = Kind::SettingRow.inset();
        let inside = named(&found, "appearance/card/about/inside");
        assert_eq!((inside.x, inside.width), (inset.left, 100.0), "in {width}");
    }
    let centred: Part<'static, ()> = SettingsSection::new("s", "S")
        .part(
            "about",
            ["Version"],
            block(100.0, 60.0).named("inside").centred(),
        )
        .into();
    let found = boxes_in(&centred, 400.0, 2000.0);
    let item = named(&found, "s/card/about");
    assert_eq!((item.x, item.width), (0.0, 400.0));
    assert_eq!(named(&found, "s/card/about/inside").x, 150.0);
}

// What `.grows()` said on a frame does. A frame is as wide as its content
// and its inset, in a holder that gives it more: told to grow it is given
// the holder's width, and its box is that wide, with the content at the
// inset as it was. (It was as wide as its content came out and no more,
// whatever it was given: the width it was told to take was planned for
// and left outside its box.)
#[test]
fn a_frame_that_grows_has_the_width_it_is_given() {
    for kind in [Kind::ListRow, Kind::SettingRow, Kind::Card] {
        let inset = kind.inset();
        let holder = |grows: bool| -> Part<'static, ()> {
            let framed = frame(kind, block(100.0, 20.0).named("inside"));
            let framed = if grows {
                framed.grows()
            } else {
                framed.into_part()
            };
            column(Kind::GroupRelated, [framed.named("frame")]).named("holder")
        };
        let found = boxes_in(&holder(false), 400.0, 2000.0);
        assert_eq!(
            named(&found, "holder/frame").width,
            100.0 + inset.left + inset.right,
            "{kind:?}"
        );
        let found = boxes_in(&holder(true), 400.0, 2000.0);
        let framed = named(&found, "holder/frame");
        assert_eq!((framed.x, framed.width), (0.0, 400.0), "{kind:?}");
        let inside = named(&found, "holder/frame/inside");
        assert_eq!((inside.x, inside.width), (inset.left, 100.0), "{kind:?}");
    }
}

/// The words of a setting that can be reset
pub(crate) fn reset_words() -> ResetWords {
    ResetWords {
        reset: "Reset to default".into(),
        at_default: "This setting is already at its default".into(),
        changed: "Changed from its default".into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    Copied,
    Reset,
}

/// What a row is told of its menu
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    /// It has an item of the application's
    item: bool,
    /// Whether the setting is changed, where it can be reset
    changed: Option<bool>,
}

/// A section of one row, `sheets/card/margin`, told `told`
fn section_told(told: Told) -> View<'static, Sent> {
    let row = SettingRow::new("Margin", block(100.0, 26.0)).description("Beside each sheet.");
    let row = match told.item {
        true => row.menu(Menu::new().item(MenuItem::new("Copy its name", Sent::Copied))),
        false => row,
    };
    let row = match told.changed {
        Some(changed) => row.changed(changed, Sent::Reset, &reset_words()),
        None => row,
    };
    let section = SettingsSection::new("sheets", "Sheets").rows([("margin", row)]);
    stages(Vec::<Part<'static, Sent>>::new(), Part::from(section))
}

const WINDOW: Size = Size::new(500.0, 300.0);
const LEFT: mouse::Button = mouse::Button::Left;
const RIGHT: mouse::Button = mouse::Button::Right;

/// That section in a window, and the box of the part of the row at `path`
fn in_a_window(told: Told, path: &str) -> (Mounted, Rectangle) {
    let boxes = section_told(told).shown(&renderer(), WINDOW).boxes();
    let part = named(&boxes, &format!("sheets/card/margin{path}"));
    let mut window = Mounted::new(WINDOW);
    window.frame(&move || section_told(told).into(), Instant::now());
    (window, part)
}

// A change of a setting moves nothing: at every width a changed row and the
// same row at its default have the same boxes, the dot's room among them. The
// title here wraps in the narrow ones. And beside a row that was told nothing
// of a default the label and the control are where they were, with a
// description or without.
#[test]
fn a_change_of_a_setting_moves_nothing_in_its_row() {
    for description in ["", "How wide the text of a sheet is, from edge to edge."] {
        let row = |changed: Option<bool>| -> View<'static, ()> {
            let title = "The width of the reading column";
            let row = SettingRow::new(title, block(100.0, 26.0)).description(description);
            let row = match changed {
                Some(changed) => row.changed(changed, (), &reset_words()),
                None => row,
            };
            let row = row.in_place(Place::Card, InItsCard::default()).named("row");
            stages(Vec::<Part<'static, ()>>::new(), row)
        };
        for width in (210..700).step_by(7).map(|width| width as f32) {
            let room = Size::new(width, 2000.0);
            let at = |changed| row(changed).shown(&renderer(), room).boxes();
            let (changed, default) = (at(Some(true)), at(Some(false)));
            assert_eq!(changed, default, "{width}");
            let label = named(&changed, "row/label");
            let dot = named(&changed, "row/label/changed");
            assert_eq!(dot.size(), Size::new(6.0, 6.0), "{width}");
            assert!(dot.x + dot.width <= label.x + label.width, "{width}");
            let untold = at(None);
            let there = |boxes, path| {
                let part: Rectangle = named(boxes, path);
                (part.x, part.width)
            };
            for path in ["row/label", "row/control"] {
                assert_eq!(
                    there(&changed, path),
                    there(&untold, path),
                    "{width} {path}"
                );
            }
        }
    }
}

// The row has one menu: the application's items, then "Reset to default" as a
// group after them. It opens from anywhere in the row, and choosing sends.
#[test]
fn a_rows_menu_has_the_applications_items_and_then_reset() {
    let told = Told {
        item: true,
        changed: Some(true),
    };
    let view = move || section_told(told).into();
    let (mut window, row) = in_a_window(told, "");
    let at = Point::new(row.x + 5.0, row.y + 5.0);
    window.press(&view, at, RIGHT);
    let box_of = |window: &Mounted, word| window.menu_row(word).expect("the row is there");
    let copy = box_of(&window, "Copy its name");
    let reset = box_of(&window, "Reset to default");
    assert!(reset.y > copy.y + copy.height, "a line is between them");
    let sent = window.press(&view, reset.center(), LEFT);
    assert_eq!(sent, [Sent::Reset]);
    window.press(&view, at, RIGHT);
    assert_eq!(window.press(&view, copy.center(), LEFT), [Sent::Copied]);
}

// At its default there is nothing to reset: the item is there, sends nothing
// and says why, whether the application has items of its own or not.
#[test]
fn reset_is_there_and_says_why_where_a_setting_is_at_its_default() {
    for item in [false, true] {
        let told = Told {
            item,
            changed: Some(false),
        };
        let view = move || section_told(told).into();
        let (mut window, row) = in_a_window(told, "");
        window.press(&view, Point::new(row.x + 5.0, row.y + 5.0), RIGHT);
        let reset = window.menu_row("Reset to default").expect("it is there");
        assert_eq!(window.menu_row("Copy its name").is_some(), item);
        assert_eq!(window.press(&view, reset.center(), LEFT), []);
        window.wait(&view);
        window.frame(&view, Instant::now());
        let informed = window.informing().expect("it says why");
        assert!(informed.intersects(&reset), "{informed:?} {reset:?}");
    }
}

// A row that was told neither word has no menu, and one whose menu has nothing
// in it opens nothing.
#[test]
fn a_row_told_neither_word_has_no_menu() {
    for (told, opens) in [
        (Told::default(), false),
        (
            Told {
                item: true,
                changed: None,
            },
            true,
        ),
        (
            Told {
                item: false,
                changed: Some(true),
            },
            true,
        ),
    ] {
        let view = move || section_told(told).into();
        let (mut window, row) = in_a_window(told, "");
        window.press(&view, row.center(), RIGHT);
        assert_eq!(window.open_menu().is_some(), opens, "{told:?}");
        assert_eq!(window.menu_mistakes(), []);
    }
}

// The dot is drawn in the accent where the setting is changed, and says so
// under the pointer. At the default its room is empty and says nothing.
#[test]
fn the_dot_is_drawn_and_has_its_tip_while_the_setting_is_changed() {
    let accent = cosmic::Theme::light().cosmic().accent_color();
    let accent = [accent.red, accent.green, accent.blue].map(|part| (part * 255.0).round() as u8);
    for changed in [true, false] {
        let told = Told {
            item: false,
            changed: Some(changed),
        };
        let view = move || section_told(told).into();
        let (mut window, dot) = in_a_window(told, "/label/changed");
        let pixels = window.drawn(&view);
        let at = dot.center().y as usize * WINDOW.width as usize + dot.center().x as usize;
        let pixel = pixels.chunks(4).nth(at).expect("it is in the window");
        assert_eq!(pixel[..3] == accent, changed, "{pixel:?} {accent:?}");
        window.point(&view, dot.center());
        window.wait(&view);
        window.frame(&view, Instant::now());
        assert_eq!(window.informing().is_some(), changed);
    }
}

/// A section of `items` rows in a card, one row of 48 under another, with
/// the one named `highlighted` highlighted. The names are made as an
/// application makes them, and so are not the same strings.
fn section_of(items: usize, highlighted: Option<&str>) -> Part<'static, ()> {
    let row = |_| SettingRow::new("Tides", block(52.0, 26.0));
    SettingsSection::new("sheets", "Sheets")
        .rows((0..items).map(|at| (format!("row-{at}"), row(at))))
        .highlighted(highlighted.map(|name| name.to_owned().into()))
        .into()
}

// A section told to highlight an item lays the wash over the whole of the
// item's box, from side to side of the card, with the card's corners where
// the item reaches them and square ones where it meets another. The lines
// beside it, the other items and every box are as they were.
#[test]
fn a_card_highlights_the_whole_of_one_item_with_its_own_corners() {
    let _size =
        crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Fourteen);
    let theme = cosmic::Theme::light();
    let size = Size::new(400, 220);
    let ground = cosmic::iced::Color::from_rgb(0.0, 0.5, 0.0);
    let ink = cosmic::iced::Color::BLACK;
    let picture =
        |part: &Part<'static, ()>| -> Picture { drawn(part, &theme, size, ground, (ink, ink)) };
    let paint = Kind::SettingsCard
        .surface()
        .expect("a card has a surface")
        .paint(&theme);
    let washed = bytes(crate::kept::flat(paint.highlight.into(), paint.fill));
    assert!(!same(washed, bytes(paint.fill)));
    for (items, which) in [(1, 0), (3, 0), (3, 1), (3, 2)] {
        let name = format!("row-{which}");
        let (told, plain) = (section_of(items, Some(&name)), section_of(items, None));
        let boxes = boxes_in(&told, 400.0, 220.0);
        assert_eq!(boxes, boxes_in(&plain, 400.0, 220.0));
        let item = named(&boxes, &format!("sheets/card/{name}"));
        assert_eq!((item.x, item.width), (0.0, 400.0));
        let (told, plain) = (picture(&told), picture(&plain));
        let (first, last) = (which == 0, which + 1 == items);
        let what = format!("item {which} of {items}");
        // The four corner pixels: the ground where the card's corner is
        // round, the wash where the item is square.
        let (top, bottom) = (item.y as u32, (item.y + item.height) as u32 - 1);
        for (y, round) in [(top, first), (bottom, last)] {
            for x in [0, 399] {
                let expected = if round { bytes(ground) } else { washed };
                let found = told.at(x, y);
                assert!(same(found, expected), "{what} {x},{y}: {found:?}");
            }
            // And along the edge between them, the wash.
            for x in [12, 200, 387] {
                assert!(same(told.at(x, y), washed), "{what} {x},{y}");
            }
        }
        // The sides, half way down.
        for x in [0, 399] {
            assert!(same(told.at(x, item.center_y() as u32), washed), "{what}");
        }
        // Nothing else is another.
        for y in (0..top).chain(bottom + 1..220) {
            for x in 0..400 {
                assert_eq!(told.at(x, y), plain.at(x, y), "{what} {x},{y}");
            }
        }
    }
}

// Every section may be told the one name: where no item has it, nothing is
// highlighted.
#[test]
fn a_name_that_no_item_has_highlights_nothing() {
    let theme = cosmic::Theme::light();
    let size = Size::new(300, 220);
    let ink = cosmic::iced::Color::BLACK;
    let [told, plain] = [Some("willow"), None]
        .map(|name| drawn(&section_of(3, name), &theme, size, ink, (ink, ink)));
    for y in 0..220 {
        for x in 0..300 {
            assert_eq!(told.at(x, y), plain.at(x, y), "{x},{y}");
        }
    }
}

// The words of a search are marked in a section's heading and in a row's
// title and description, where the row can be reset too, and nothing moves.
#[test]
fn a_search_is_marked_in_the_heading_and_in_the_rows() {
    let section = |typed: &str, reset: bool| -> Part<'static, ()> {
        let words = crate::view::SearchWords::typed(typed);
        let mut row =
            SettingRow::new("Tides", block(52.0, 26.0)).description("When the tides turn.");
        row.words = words.clone();
        let row = match reset {
            true => row.changed(true, (), &reset_words()),
            false => row,
        };
        SettingsSection::new("tides", "Tides")
            .marking(&words)
            .rows([("turn", row)])
            .into()
    };
    for reset in [false, true] {
        let (plain, told) = (section("", reset), section("tides", reset));
        // A row that can be reset has a tip, which only a window lays out: the
        // lines of pixels below say that nothing in it moved.
        if !reset {
            assert_eq!(
                boxes_in(&plain, 400.0, 120.0),
                boxes_in(&told, 400.0, 120.0)
            );
        }
        let [plain, told] = [plain, told].map(|part| {
            let view = || -> Element<'static, ()> {
                stages(Vec::<Part<'static, ()>>::new(), part.clone()).into()
            };
            Mounted::new(Size::new(400.0, 120.0)).drawn(&view)
        });
        let line = |picture: &[u8], y: usize| picture[y * 1600..(y + 1) * 1600].to_vec();
        let row_changes = |y: usize| line(&plain, y) != line(&told, y);
        // The heading's line, the title's and the description's, each marked
        // from its first row of pixels to its last; and the gaps between not.
        for (from, to) in [(0, 22), (38, 58), (62, 80)] {
            assert!((from..to).all(row_changes), "{from} to {to}, {reset}");
        }
        for y in [23, 37, 59, 61, 81] {
            assert!(!row_changes(y), "{y}, {reset}");
        }
    }
}

// A section is made in one way, whether it is a part by itself or a group of a
// list: the same names, and the same boxes.
#[test]
fn a_section_in_a_list_is_the_section_by_itself() {
    use crate::view::{ColumnWidth, ListState, list, measures};
    let section = || {
        SettingsSection::new("appearance", "Appearance")
            .rows([
                ("theme", SettingRow::new("Theme", block(71.0, 26.0))),
                ("density", SettingRow::new("Density", block(275.0, 26.0))),
            ])
            .part("about", ["Version"], block(100.0, 60.0).named("inside"))
    };
    let alone = boxes_in(&section().into(), 240.0, 2000.0);
    let state = ListState::new();
    let listed = list(&state, |_| ())
        .groups([section().into()])
        .in_one_column(ColumnWidth::up_to(measures::SEARCH))
        .into_part();
    let listed: Vec<_> = boxes_in(&listed, 240.0, 2000.0)
        .into_iter()
        .filter_map(|(path, bounds)| {
            let (_, path) = path.split_once("column-1/")?;
            Some((path.to_owned(), bounds))
        })
        .collect();
    assert!(alone.len() > 5);
    assert_eq!(listed, alone);
}

/// Every control that a row can have, disabled for `reason`.
fn disabled_controls(reason: &'static str) -> Vec<Part<'static, ()>> {
    use crate::dropdown::Dropdown;
    use crate::view::choice::numbered;
    use crate::view::{ActionButton, IconToggle, Segments, Slider, Switch};
    let pin = cosmic::widget::icon::from_name("view-pin-symbolic").handle();
    vec![
        Switch::new(true, |_| ()).disabled(reason).into(),
        Dropdown::new(numbered(["Oak", "Pine"]), &0, |_| ())
            .disabled(reason)
            .into(),
        Segments::new(numbered(["Oak", "Pine"]), &0, |_| ())
            .disabled(reason)
            .into(),
        Slider::new(0..=4, 1, 2, |_| ()).disabled(reason).into(),
        ActionButton::secondary("Choose", ())
            .disabled(reason)
            .into(),
        IconToggle::new(pin, "Settings", true, |_| ())
            .disabled(reason)
            .into(),
    ]
}

// Why a control cannot be used is said once. Where the row's description is the
// reason, the control has no tip of it and assistive technology is not told it
// of the control; where the description is another text, both are.
#[test]
fn a_reason_that_the_description_gives_is_said_once() {
    const REASON: &str = "The screen is mirrored.";
    const AN_ICON: usize = 5;
    let room = Size::new(700.0, 90.0);
    for (at, control) in disabled_controls(REASON).into_iter().enumerate() {
        for (description, says_it) in [(REASON, false), ("How bright it is.", true)] {
            let row = SettingRow::new("Glow", control.clone()).description(description);
            let row: Part<'static, ()> = SettingsSection::new("screen", "Screen")
                .rows([("glow", row)])
                .into();
            #[cfg(feature = "a11y")]
            {
                let told = crate::view::part_tests::told(&row, room);
                let reasons = told.iter().filter(|node| {
                    [node.description(), node.label(), node.value()].contains(&Some(REASON))
                });
                let of_a_control = told
                    .iter()
                    .filter(|node| node.description() == Some(REASON));
                assert_eq!(reasons.count(), 1, "control {at}, {description}");
                assert_eq!(of_a_control.count(), usize::from(says_it), "control {at}");
            }
            let view = || -> Element<'static, ()> {
                stages(Vec::<Part<'static, ()>>::new(), row.clone()).into()
            };
            // A tip is laid out inside a window alone
            let boxes = {
                let _window = crate::window::Context::default().enter();
                boxes_in(&row, room.width, room.height)
            };
            let control = (boxes.iter())
                .find(|(path, _)| path.ends_with("control"))
                .map(|(_, bounds)| *bounds);
            let Some(control) = control else {
                panic!("the row has its control in {boxes:?}");
            };
            let mut window = Mounted::new(room);
            window.frame(&view, Instant::now());
            window.point(&view, control.center());
            window.wait(&view);
            // An icon's tip gives its name, whatever else it says
            let has_a_tip = at == AN_ICON || says_it;
            assert_eq!(window.informing().is_some(), has_a_tip, "control {at}");
        }
    }
    // So an icon's is read: it is that of the icon that can be used, but where
    // the reason is said by nothing else
    let room = Size::new(700.0, 260.0);
    let tip = |reason: Option<&'static str>, description| {
        let pin = cosmic::widget::icon::from_name("view-pin-symbolic");
        let icon = crate::view::IconToggle::new(pin, "Settings", true, |_| ());
        let row = SettingRow::new("Glow", icon.disabled(reason)).description(description);
        let row: Part<'static, ()> = SettingsSection::new("screen", "Screen")
            .rows([("glow", row)])
            .into();
        let boxes = {
            let _window = crate::window::Context::default().enter();
            boxes_in(&row, room.width, room.height)
        };
        let control = boxes.iter().find(|(path, _)| path.ends_with("control"));
        let (_, control) = control.expect("the row has its control");
        let view = || -> Element<'static, ()> {
            stages(Vec::<Part<'static, ()>>::new(), row.clone()).into()
        };
        Mounted::said_of(&view, room, *control)
    };
    for (description, says_it) in [(REASON, false), ("How bright it is.", true)] {
        let says_more = tip(Some(REASON), description) != tip(None, description);
        assert_eq!(says_more, says_it, "{description}");
    }
}

/// Where a setting's row may hold a text entry
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holds {
    Control,
    SharedControl,
    Preview,
    Under,
}

/// Who types in a row's text entry keeps the focus, the caret and what is typed, whichever
/// arrangement the row takes, down to the one in which each part scrolls sideways. The
/// row's parts are told of by their names alone, so this is what a name does.
#[test]
fn typing_goes_on_as_a_row_changes_its_arrangement() {
    /// Wide enough for each arrangement in turn, there and back
    const WIDTHS: [f32; 9] = [
        900.0, 640.0, 420.0, 300.0, 120.0, 300.0, 420.0, 640.0, 900.0,
    ];
    for holds in [
        Holds::Control,
        Holds::SharedControl,
        Holds::Preview,
        Holds::Under,
    ] {
        let typed = Rc::new(RefCell::new(ShortTextBox::<()>::starting_with("elm")));
        let view = {
            let typed = typed.clone();
            move || -> Element<'static, Action> {
                let now = typed.borrow().as_it_is();
                let entry = TextEntry::new(Box::leak(Box::new(now)), |action| action);
                let block = || block(180.0, 32.0);
                let row = match holds {
                    Holds::Control => SettingRow::new("Tree", entry).preview(block()),
                    Holds::SharedControl => SettingRow::new("Tree", entry).shared(
                        false,
                        |_| Action::Undo,
                        &super::shared_tests::shared_words(),
                    ),
                    Holds::Preview => SettingRow::new("Tree", block()).preview(entry),
                    Holds::Under => SettingRow::new("Tree", block()).under(entry),
                };
                let row = row
                    .in_place(Place::Card, InItsCard::default())
                    .named("tree");
                stages([] as [Part<'_, Action>; 0], row).into()
            }
        };
        let mut window = Mounted::new(Size::new(WIDTHS[0], 400.0));
        window.frame(&view, Instant::now());
        // "Use shared" stands before the entry
        let stops = if holds == Holds::SharedControl { 2 } else { 1 };
        for _ in 0..stops {
            window.tab(&view, false);
        }
        // They type before what is there, so a caret that is lost is seen
        window.send(&view, &[key_down(Named::Home)]);
        let mut expected = String::new();
        for (width, letter) in WIDTHS.into_iter().zip('a'..) {
            window.resize(Size::new(width, 400.0));
            window.frame(&view, Instant::now());
            for action in window.send(&view, &[typing(letter)]) {
                typed.borrow_mut().perform(action);
            }
            window.frame(&view, Instant::now());
            expected.push(letter);
            let now = typed.borrow().value().to_owned();
            assert_eq!(now, format!("{expected}elm"), "{holds:?} at {width}");
        }
    }
}
