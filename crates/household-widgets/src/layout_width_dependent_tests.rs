// SPDX-License-Identifier: GPL-3.0-only

//! Content whose height depends on its width, planned at the width it is
//! allocated.
//!
//! The paragraph (`wrapping`) measures one line, 120 × 10, and is usable from
//! 30 wide; narrower it takes more lines: 20 high at 60 to 119 wide, 30 at 40
//! to 59, 40 at 30 to 39. Wherever it is placed, it is planned at the width
//! its parent allocates it, so its plan's height, and the floor of height
//! the plan records (`GeometryPlan::minimum_height`), are those at that
//! width, not the one line its measurement gives.

use super::test_fixtures::*;
use super::*;
use crate::test_renderer::renderer;

// At 50 wide the paragraph needs three lines, and that height is its floor.
#[test]
fn a_wrapping_leaf_measures_one_line_and_is_planned_at_its_width() {
    assert_eq!(
        measure(&wrapping()),
        MeasuredSize {
            preferred: Size::new(120.0, 10.0),
            minimum: Size::new(30.0, 10.0),
        }
    );
    let plan = query_at(&wrapping(), 50.0, 100.0).unwrap();
    assert_eq!(plan.size, Size::new(50.0, 30.0));
    assert_eq!(plan.minimum_height(), 30.0);
}

// In 100 the part keeps its 60, which it cannot go below, and the paragraph
// takes the 40 left, where it needs three lines. The row is that high, with
// the part centred in it, and its floor of height is the paragraph's at 40.
#[test]
fn a_row_plans_wrapping_content_at_the_width_it_allocates() {
    let row = row_child(vec![wrapping(), part(60.0, 60.0, 10.0)], 0.0);
    let plan = query_at(&row, 100.0, 100.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [40.0, 30.0]),
            (1, [40.0, 10.0], [60.0, 10.0]),
        ]
    );
    assert_eq!(plan.size, Size::new(100.0, 30.0));
    assert_eq!(plan.minimum_height(), 30.0);
}

// The row's measurement promises one line, 10 high; at the 40 the row gives
// the paragraph it needs 30, and a row 25 high fails with that.
#[test]
fn a_row_too_low_for_wrapped_content_fails_with_its_height_at_its_width() {
    let row = row_child(vec![wrapping(), part(60.0, 60.0, 10.0)], 0.0);
    assert_eq!(measure(&row).minimum.height, 10.0);
    assert_eq!(query_at(&row, 100.0, 25.0), Err(no_fit(30.0, 25.0)));
}

// The part's floor of 80 and the paragraph's of 30 do not fit side by side
// in 100 with a gap of 10, so the paragraph starts a second row. Each row is
// given the whole 100, and the paragraph, 100 wide, needs two lines.
#[test]
fn a_wrap_that_wraps_plans_wrapping_content_at_its_rows_width() {
    let wrap = wrap_child(vec![part(80.0, 80.0, 10.0), wrapping()], 10.0);
    let plan = query_at(&wrap, 100.0, 100.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [80.0, 10.0]),
            (1, [0.0, 20.0], [100.0, 20.0]),
        ]
    );
    assert_eq!(plan.rows, vec![vec![0], vec![1]]);
    assert_eq!(plan.size, Size::new(100.0, 40.0));
    assert_eq!(plan.minimum_height(), 40.0);
}

// A padding of 5 leaves the paragraph 60 of the frame's 70: two lines.
#[test]
fn a_frame_plans_wrapping_content_at_the_width_inside_its_padding() {
    let frame = framed_child(wrapping(), 5.0, |content| content);
    let plan = query_at(&frame, 70.0, 100.0).unwrap();
    assert_eq!(placed(&plan), vec![(0, [5.0, 5.0], [60.0, 20.0])]);
    assert_eq!(plan.size, Size::new(70.0, 30.0));
    assert_eq!(plan.minimum_height(), 30.0);
}

// At Preferred the family is the paragraph, planned at the 40 it is given.
#[test]
fn forms_plan_wrapping_content_at_the_width_they_are_given() {
    let family = forms(vec![
        (Level::Preferred, wrapping()),
        (Level::Strong, part(30.0, 30.0, 10.0)),
    ]);
    let plan = query_at(&family, 40.0, 100.0).unwrap();
    assert_eq!(plan.size, Size::new(40.0, 30.0));
    assert_eq!(plan.minimum_height(), 30.0);
}

// A column in a row in a column. The outer column gives the row its 100.
// The row shares that between the inner column, shrunk from its paragraph's
// 120 by the whole shortage of 80 to 40, and the part's 60. The inner column
// gives the paragraph its 40: three lines, 30 high, above a part 10 high. The
// row is as high as the inner column, 40, and the outer column 10 more.
#[test]
fn nested_arrangements_plan_wrapping_content_at_the_width_each_allocates() {
    let inner = column_child(vec![wrapping(), part(30.0, 30.0, 10.0)], 0.0);
    let row = row_child(vec![inner, part(60.0, 60.0, 20.0)], 0.0);
    let outer = column_child(vec![part(100.0, 100.0, 10.0), row], 0.0);
    let plan = query_at(&outer, 100.0, 1000.0).unwrap();
    assert_eq!(
        placed(&plan),
        vec![
            (0, [0.0, 0.0], [100.0, 10.0]),
            (1, [0.0, 10.0], [100.0, 40.0]),
        ]
    );
    assert_eq!(plan.size, Size::new(100.0, 50.0));
    assert_eq!(plan.minimum_height(), 50.0);
    let row = &plan.children[1].geometry;
    assert_eq!(
        placed(row),
        vec![
            (0, [0.0, 0.0], [40.0, 40.0]),
            (1, [40.0, 10.0], [60.0, 20.0]),
        ]
    );
    assert_eq!(row.minimum_height(), 40.0);
    let inner = &row.children[0].geometry;
    assert_eq!(
        placed(inner),
        vec![
            (0, [0.0, 0.0], [40.0, 30.0]),
            (1, [0.0, 30.0], [30.0, 10.0]),
        ]
    );
    assert_eq!(inner.minimum_height(), 40.0);
}

// A leaf's measured height is its height at its measured width, for a
// leaf whose view has no width of its own.
//
// The toolkit's column, measured with no room, is as wide as the widest of
// its parts that do not fill their width, and lays the parts that do fill
// out in that width. A column whose every part fills is therefore no width
// at all, and its parts are laid out in a width of nothing: a text that
// breaks inside a word that does not fit alone takes a line for each
// letter there, and a text that breaks between words only takes a line for
// each word. So such a leaf answers no width, and the height it has at
// none.
//
// With nothing declared it stays so, since nothing has said how wide it
// is. A declaration that gives it a width to prefer has the engine ask it
// its height there (`household_layout::Child::query`: "a leaf's measured
// height is its height at its measured width"). So a leaf given a least
// width by the older declaration measures the height its plan has, a fixed
// height round it is not raised to a height it never has, and the kit's
// menu, which is such a leaf with its widths from its own probes, measures
// its one row.
#[test]
fn a_leaf_whose_view_only_fills_measures_its_height_at_the_width_declared_for_it() {
    use cosmic::iced::widget::text::Wrapping;
    let renderer = renderer();
    let text = |content: &'static str, wrapping: Wrapping| {
        widget::text(content).width(Length::Fill).wrapping(wrapping)
    };
    let alone = |content: &'static str, wrapping: Wrapping| -> Child<'static, ()> {
        child(move |_| text(content, wrapping).into())
    };
    let filling = |content: &'static str, wrapping: Wrapping| -> Child<'static, ()> {
        child(move |_| widget::column![text(content, wrapping)].into())
    };
    let preferred = |part: &Child<'static, ()>| part.query(Level::Preferred, &renderer).preferred;
    let planned = |part: &Child<'static, ()>| {
        part.query_at(Level::Preferred, &renderer, Size::new(300.0, f32::INFINITY))
            .unwrap()
            .size
    };
    // A text by itself prefers its one line, though it fills its width.
    let line = preferred(&alone("Open", Wrapping::WordOrGlyph));
    assert!(line.width > 20.0 && line.height > 10.0, "{line:?}");
    assert_eq!(preferred(&alone("Open", Wrapping::Word)), line);

    // In a column of its own, with no width declared, it is measured at
    // no width: four letters on four lines, and three words on three.
    let lines = |count: f32| line.height * count;
    let by_letter = || filling("Open", Wrapping::WordOrGlyph);
    let by_word = || filling("Open the file", Wrapping::Word);
    assert_eq!(preferred(&by_letter()), Size::new(0.0, lines(4.0)));
    assert_eq!(preferred(&by_word()), Size::new(0.0, lines(3.0)));
    // (One word that breaks between words only does not obey a width of
    // nothing, and is one line.)
    assert_eq!(
        preferred(&filling("Open", Wrapping::Word)),
        Size::new(0.0, lines(1.0))
    );

    // Given a least width by the older declaration, each measures the
    // height it has there, which is the height of its plan.
    let one_line = by_letter().minimum_width(|_, _| 60.0);
    assert_eq!(preferred(&one_line), Size::new(60.0, lines(1.0)));
    assert_eq!(planned(&one_line), Size::new(60.0, lines(1.0)));
    let one_line = by_word().minimum_width(|_, _| 200.0);
    assert_eq!(preferred(&one_line), Size::new(200.0, lines(1.0)));
    assert_eq!(planned(&one_line), Size::new(200.0, lines(1.0)));
    // Too narrow for its three words on a line, it measures the lines it
    // takes there: two, where two of the words fit.
    let two_words = preferred(&alone("Open the", Wrapping::Word)).width.ceil();
    let two_lines = by_word().minimum_width(move |_, _| two_words);
    assert_eq!(preferred(&two_lines), Size::new(two_words, lines(2.0)));
    assert_eq!(planned(&two_lines), Size::new(two_words, lines(2.0)));
    // A preferred width is asked for likewise.
    let preferring = by_letter().preferred_width(60.0);
    assert_eq!(preferred(&preferring), Size::new(60.0, lines(1.0)));

    // A fixed height is no less than the measured one, which is one line:
    // it stands.
    let fixed = filling("Open", Wrapping::WordOrGlyph)
        .minimum_width(|_, _| 60.0)
        .fixed_dimensions(None, Some(30.0));
    assert!(lines(1.0) < 30.0 && 30.0 < lines(4.0));
    assert_eq!(planned(&fixed), Size::new(60.0, 30.0));

    // The kit's menu is a card that fills round rows that fill, with its
    // least and its preferred width from its own probes. A menu of one
    // row measures that row in its card, 56 high, whatever the row's
    // words: as high as it is planned.
    let menu = |label: &'static str| {
        crate::menu_surface::MenuSurface::new(
            crate::menu::Menu::new().item(crate::menu::MenuItem::new(label, ())),
            |name| widget::icon::from_name(name).handle(),
            crate::popup::Anchors::default(),
            "menu".into(),
        )
        .panels(widget::Id::new("source"), vec![], |_| (), |_| ())
        .remove(0)
        .stages
        .remove(0)
        .content
    };
    for label in [
        "Open",
        "Open in Files",
        "Open the containing folder in Files",
    ] {
        let menu = menu(label);
        let measured = preferred(&menu);
        assert_eq!(measured.height, 56.0, "{label}");
        assert_eq!(planned(&menu).height, 56.0, "{label}");
    }
}
