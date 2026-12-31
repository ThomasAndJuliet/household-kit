// SPDX-License-Identifier: GPL-3.0-only

//! The reader of the specification's pages, and the comparison of a view
//! with a frame (`spec.rs`).
//!
//! The comparison is tested on one small frame, `thing`. The frame's text
//! is written here by hand, word by word, except its boxes, which are
//! those of the view built to match it: the tests are about what is
//! compared, not about the kit's spacing. Every kind of difference is then
//! produced by a view built to have it ([`Change`]).

use super::*;
use crate::test_renderer::renderer;
use crate::view::part_tests::block;
use crate::view::{
    IntoPart, Part, Stage, View, column, measures, own_root, row, scroller, sideways, stages, wrap,
};

/// The measures of the views here.
mod named {
    use crate::view::Measure;

    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of measures, not the rule of texts: a measure is made here, in a measures module"
    )]
    pub const WIDE_CARD: Measure = Measure::named("WIDE_CARD", 300.0);
}

// The reader.

const SMALL: &str = "# page\tView: Small\n\
# source\tabc\n\
frame\tthing\t2\tPreferred\t400x300\tStage=2;Place=Card\topen=Agents;rest=tab 4, a=b\tPage\theight=ranges\n\
part\tthing/row\t24\t0\t352\t36.5\tListRow\t-\n\
part\tthing/row/label\t24\t8\t160.03\t20\t-\tfloor=label;grows=true;share=shrinks\n\
frame\t-\t-\t-\t360x180\t-\t-\t-\t-\n\
part\tlone\t-4\t0\t10\t10\t-\t-\n";

#[test]
fn a_page_is_read_into_its_frames_and_their_parts() {
    let page = Page::read(SMALL).expect("the page reads");
    assert_eq!(page.name, "View: Small");
    assert_eq!(page.frames.len(), 2);

    let thing = &page.frames[0];
    assert_eq!(thing.path.as_deref(), Some("thing"));
    assert_eq!(thing.stage, Some(2));
    assert_eq!(thing.level.as_deref(), Some("Preferred"));
    assert_eq!(thing.room, Size::new(400.0, 300.0));
    let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
    assert_eq!(thing.variant, [pair("Stage", "2"), pair("Place", "Card")]);
    // A value may hold `=`: the pair is cut at the first.
    assert_eq!(
        thing.facts,
        [pair("open", "Agents"), pair("rest", "tab 4, a=b")]
    );
    // The frame is the first of its parts: its path, the room, its kind
    // and its words.
    assert_eq!(
        thing.parts[0],
        DrawnPart {
            path: "thing".to_owned(),
            bounds: Rectangle::new(cosmic::iced::Point::ORIGIN, Size::new(400.0, 300.0)),
            kind: Some("Page".to_owned()),
            layout: vec![pair("height", "ranges")],
            text: Vec::new(),
        }
    );
    assert_eq!(thing.parts.len(), 3);
    let label = thing.part("thing/row/label").expect("the label");
    assert_eq!(
        label.bounds,
        Rectangle {
            x: 24.0,
            y: 8.0,
            width: 160.03,
            height: 20.0
        }
    );
    assert_eq!(label.kind, None);
    assert_eq!(label.word("floor"), Some("label"));
    assert_eq!(label.word("cap"), None);
    assert_eq!(
        thing.part("thing/row").and_then(|row| row.kind.as_deref()),
        Some("ListRow")
    );

    // A frame without a path, a stage or a level: it is no part of its
    // own, and its parts are the lines after it.
    let lone = &page.frames[1];
    assert_eq!(
        (lone.path.as_deref(), lone.stage, &lone.level),
        (None, None, &None)
    );
    assert_eq!(lone.parts.len(), 1);
    assert_eq!(lone.parts[0].bounds.x, -4.0);
}

/// The texts of the part `thing/a` on a page whose frame line ends in
/// `frame` and whose part line ends in `part`: each the last field with
/// its tab before it, or nothing for a line written without the field.
fn texts(frame: &str, part: &str) -> Result<(Vec<String>, Vec<String>), Malformed> {
    let page = Page::read(&format!(
        "# page\tP\nframe\tthing\t1\tPreferred\t10x10\t-\t-\t-\t-{frame}\n\
         part\tthing/a\t0\t0\t1\t1\t-\t-{part}\n"
    ))?;
    let of = |path: &str| {
        page.frames
            .first()
            .and_then(|frame| frame.part(path))
            .map(|part| part.text.clone())
            .unwrap_or_default()
    };
    Ok((of("thing"), of("thing/a")))
}

#[test]
fn a_parts_texts_are_read_where_its_line_gives_them() {
    let none = (Vec::<String>::new(), Vec::<String>::new());
    let read = |frame: &str, part: &str| texts(frame, part).expect("the page reads");
    // A line written without the field, and one whose field is `-`: the
    // part has no text of its own.
    assert_eq!(read("", ""), none);
    assert_eq!(read("\t-", "\t-"), none);
    // The field is the last of a frame's line and of a part's. Either
    // line may have it without the other.
    assert_eq!(
        read("\tSettings", ""),
        (vec!["Settings".to_owned()], Vec::new())
    );
    assert_eq!(
        read("", "\tAppearance"),
        (Vec::new(), vec!["Appearance".to_owned()])
    );
    // Several texts are parted by a pilcrow with a space each side, and
    // stay in the order written. A text may be empty.
    let of_part = |field: &str| read("", &format!("\t{field}")).1;
    assert_eq!(
        of_part("Theme ¶ Follows the system, or light, or dark"),
        ["Theme", "Follows the system, or light, or dark"]
    );
    assert_eq!(of_part("a ¶  ¶ b"), ["a", "", "b"]);
    assert_eq!(of_part(""), [""]);
    // A text is not cut at `=` or `;`, which part the words of the field
    // before it, nor at a hyphen that is not the whole field.
    assert_eq!(of_part("a=b;c - d"), ["a=b;c - d"]);
}

#[test]
fn a_text_is_written_with_four_escapes() {
    let of_part = |field: &str| texts("", &format!("\t{field}")).map(|(_, part)| part);
    let one = |text: &str| Ok(vec![text.to_owned()]);
    // A backslash, a tab, a new line and a pilcrow, each after a
    // backslash.
    assert_eq!(of_part(r"C:\\Users"), one(r"C:\Users"));
    assert_eq!(of_part(r"name\tvalue"), one("name\tvalue"));
    assert_eq!(of_part(r"first\nsecond"), one("first\nsecond"));
    assert_eq!(of_part(r"a \p b"), one("a ¶ b"));
    // An escaped pilcrow does not part two texts, and a pilcrow that
    // parts them is not in either.
    assert_eq!(
        of_part(r"one \p still one ¶ two"),
        Ok(vec!["one ¶ still one".to_owned(), "two".to_owned()])
    );
    // A backslash that is itself escaped does not escape the letter
    // after it.
    assert_eq!(of_part(r"\\t"), one(r"\t"));
    assert_eq!(of_part(r"\\\t"), one("\\\t"));
    assert_eq!(
        of_part(r"\\p ¶ \\n"),
        Ok(vec![r"\p".to_owned(), r"\n".to_owned()])
    );

    // Anything else after a backslash, a backslash at the end, and a
    // pilcrow that neither parts two texts nor is escaped: the line is
    // malformed.
    let wrong = |field: &str| {
        let error = of_part(field).expect_err("the text is malformed");
        (error.line, error.why)
    };
    assert_eq!(
        wrong(r"a\qb"),
        (
            3,
            r"in a text a backslash is followed by `\`, `t`, `n` or `p`, not by `q`".to_owned()
        )
    );
    assert_eq!(
        wrong("ends\\"),
        (
            3,
            "a text ends in a backslash that escapes nothing".to_owned()
        )
    );
    assert_eq!(
        wrong("a¶b"),
        (
            3,
            r"a pilcrow in a text is written `\p`, and between two texts it has a space each side"
                .to_owned()
        )
    );
    assert_eq!(wrong("a ¶").0, 3);
    // The frame's own text likewise, with the frame's line.
    assert_eq!(texts("\ta\\", "").map_err(|error| error.line), Err(2));
}

#[test]
fn a_label_is_the_one_or_two_texts_a_part_draws() {
    let of_part = |field: &str| texts("", &format!("\t{field}")).expect("the page reads").1;
    let drawn = |field: &str| DrawnPart {
        path: "thing/a".to_owned(),
        bounds: Rectangle::default(),
        kind: None,
        layout: Vec::new(),
        text: of_part(field),
    };
    // One text is a title; a second is its description.
    assert_eq!(
        drawn("Appearance").label(),
        Ok(LabelText {
            title: "Appearance",
            description: None
        })
    );
    assert_eq!(
        drawn("Theme ¶ Light or dark, or as the system is.").label(),
        Ok(LabelText {
            title: "Theme",
            description: Some("Light or dark, or as the system is.")
        })
    );
    // No text, and more than two, is no label.
    let not = |field: &str| drawn(field).label().expect_err("no label").to_string();
    assert_eq!(
        not("-"),
        "`thing/a` draws 0 texts, and a label draws its title, or its title and its description"
    );
    assert_eq!(
        not("Compact ¶ Standard ¶ Spacious"),
        "`thing/a` draws 3 texts, and a label draws its title, or its title and its description"
    );
}

/// The kit's pages, each with the name of its file in `spec/`.
const PAGES: [(&str, &str); 8] = [
    ("composites.spec", pages::COMPOSITES),
    ("view-composer.spec", pages::COMPOSER),
    ("view-conversation.spec", pages::CONVERSATION),
    ("view-conversation-lists.spec", pages::CONVERSATION_LISTS),
    ("view-left-panel.spec", pages::LEFT_PANEL),
    ("view-right-panel.spec", pages::RIGHT_PANEL),
    ("view-settings.spec", pages::SETTINGS),
    ("view-tab-strip.spec", pages::TAB_STRIP),
];

#[test]
fn every_page_of_the_kit_reads() {
    // No line is malformed and no two frames of a page are alike: the
    // reader refuses either.
    for (file, text) in PAGES {
        let page = Page::read(text).unwrap_or_else(|wrong| panic!("{file}: {wrong}"));
        assert!(!page.frames.is_empty(), "{file}");
        assert!(
            page.frames.iter().all(|frame| !frame.parts.is_empty()),
            "{file}"
        );
        // The exporter gives every line its texts.
        assert!(
            page.frames
                .iter()
                .flat_map(|frame| &frame.parts)
                .any(|part| !part.text.is_empty()),
            "{file}"
        );
    }
    // The Settings page: the setting row at its three stages in a card and
    // in a panel, the page at its five, and the row in a card in each of
    // its states (two frames each of Changed, Highlighted and Searched,
    // three of Unlinked and four of Preview).
    let frames = |text: &str| Page::read(text).map(|page| page.frames.len());
    assert_eq!(frames(pages::SETTINGS), Ok(6 + 5 + 13));
}

#[test]
fn the_kits_pages_are_the_files_of_the_folder() {
    // `spec::pages` holds every page the exporter wrote, as it wrote it:
    // a file added to `spec/` and not to the module would be compared by
    // no test.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec");
    let mut files: Vec<String> = std::fs::read_dir(&folder)
        .expect("the folder of the specification")
        .map(|entry| entry.expect("an entry of the folder").file_name())
        .filter_map(|name| name.into_string().ok())
        .filter(|name| name.ends_with(".spec"))
        .collect();
    files.sort();
    let mut known: Vec<&str> = PAGES.iter().map(|(file, _)| *file).collect();
    known.sort_unstable();
    assert_eq!(files, known);
    for (file, text) in PAGES {
        let written = std::fs::read_to_string(folder.join(file)).expect("the page's file");
        assert!(written == text, "{file} is not the text in `spec::pages`");
    }
}

#[test]
fn two_frames_alike_are_a_malformed_page() {
    // A test finds its frame by its path, its room and what is said of
    // it. Two frames that agree in all three could not be told apart, and
    // the page is refused at the second, which names the first. The stage
    // and the level do not tell two frames apart, nor does the order in
    // which the same things are said.
    let head = "# page\tP\n";
    let first = "frame\tpanel\t1\tPreferred\t300x400\tPlace=Side\topen=Shared;waiting=1\t-\t-\n\
                 part\tpanel/a\t0\t0\t1\t1\t-\t-\n";
    let read = |second: &str| Page::read(&format!("{head}{first}{second}\n"));
    let alike = read("frame\tpanel\t2\tMild\t300x400\tPlace=Side\twaiting=1;open=Shared\tPage\t-")
        .expect_err("two frames alike");
    assert_eq!(
        alike.to_string(),
        "line 4: this frame and the one on line 2 are alike: both are `panel` of 300x400, and \
         the same is said of both"
    );
    // What is said as a fact of one and as a variant property of the
    // other is the same thing said.
    assert_eq!(
        read("frame\tpanel\t1\t-\t300x400\tPlace=Side;open=Shared\twaiting=1\t-\t-")
            .map_err(|wrong| wrong.line),
        Err(4)
    );
    // Frames without a path are frames like any other.
    assert_eq!(
        Page::read(&format!(
            "{head}frame\t-\t-\t-\t10x10\t-\t-\t-\t-\n\nframe\t-\t-\t-\t10x10\t-\t-\t-\t-\n"
        ))
        .map_err(|wrong| wrong.to_string()),
        Err(
            "line 4: this frame and the one on line 2 are alike: both are `-` of 10x10, and the \
             same is said of both"
                .to_owned()
        )
    );
    // Another path, another room, one thing more or less said, or another
    // value: not alike.
    for second in [
        "frame\tpane\t1\tPreferred\t300x400\tPlace=Side\topen=Shared;waiting=1\t-\t-",
        "frame\tpanel\t1\tPreferred\t300x401\tPlace=Side\topen=Shared;waiting=1\t-\t-",
        "frame\tpanel\t1\tPreferred\t300x400\tPlace=Side\topen=Shared\t-\t-",
        "frame\tpanel\t1\tPreferred\t300x400\tPlace=Side\topen=Shared;waiting=1;menu=Open\t-\t-",
        "frame\tpanel\t1\tPreferred\t300x400\t-\topen=Shared;waiting=1\t-\t-",
        "frame\tpanel\t1\tPreferred\t300x400\tPlace=Side\topen=Shared;waiting=2\t-\t-",
    ] {
        assert_eq!(
            read(second).map(|page| page.frames.len()),
            Ok(2),
            "{second}"
        );
    }
}

#[test]
fn a_malformed_text_is_an_error_with_its_line() {
    let wrong = |text: &str| {
        let error = Page::read(text).expect_err("the text is malformed");
        (error.line, error.to_string())
    };
    let head = "# page\tP\n";
    let frame = "frame\tthing\t1\tPreferred\t10x10\t-\t-\t-\t-\n";

    // A frame line and a part line have their numbers of fields.
    let (line, said) = wrong(&format!("{head}frame\tthing\t1\tPreferred\t10x10\t-\t-\n"));
    assert_eq!(line, 2);
    assert_eq!(
        said,
        "line 2: a frame line has 9 fields, or 10 with its text, and this has 7"
    );
    assert_eq!(
        wrong(&format!("{head}{}\tText\tmore\n", frame.trim_end())),
        (
            2,
            "line 2: a frame line has 9 fields, or 10 with its text, and this has 11".to_owned()
        )
    );
    let (line, said) = wrong(&format!("{head}{frame}part\tthing/a\t0\t0\t1\t1\t-\n"));
    assert_eq!(
        (line, said.as_str()),
        (
            3,
            "line 3: a part line has 8 fields, or 9 with its text, and this has 7"
        )
    );
    assert_eq!(
        wrong(&format!(
            "{head}{frame}part\tthing/a\t0\t0\t1\t1\t-\t-\tText\tmore\n"
        ))
        .0,
        3
    );
    // A part belongs to the frame before it.
    assert_eq!(wrong(&format!("{head}part\ta\t0\t0\t1\t1\t-\t-\n")).0, 2);
    // A part has a path.
    assert_eq!(
        wrong(&format!("{head}{frame}part\t-\t0\t0\t1\t1\t-\t-\n")).0,
        3
    );
    // A box is numbers, and its sides are not negative.
    assert_eq!(
        wrong(&format!("{head}{frame}part\ta\tx\t0\t1\t1\t-\t-\n")).0,
        3
    );
    assert_eq!(
        wrong(&format!("{head}{frame}part\ta\t0\t0\t-1\t1\t-\t-\n")).0,
        3
    );
    assert_eq!(
        wrong(&format!("{head}{frame}part\ta\t0\tinf\t1\t1\t-\t-\n")).0,
        3
    );
    // A stage is a whole number, and a room two lengths.
    assert_eq!(
        wrong(&format!("{head}frame\tt\tone\t-\t10x10\t-\t-\t-\t-\n")).0,
        2
    );
    assert_eq!(
        wrong(&format!("{head}frame\tt\t1\t-\t10 by 10\t-\t-\t-\t-\n")).0,
        2
    );
    assert_eq!(
        wrong(&format!("{head}frame\tt\t1\t-\t10xtall\t-\t-\t-\t-\n")).0,
        2
    );
    // Words, variant properties and facts are pairs.
    assert_eq!(
        wrong(&format!("{head}{frame}part\ta\t0\t0\t1\t1\t-\tgrows\n")).0,
        3
    );
    assert_eq!(
        wrong(&format!("{head}frame\tt\t1\t-\t10x10\tCard\t-\t-\t-\n")).0,
        2
    );
    assert_eq!(
        wrong(&format!("{head}frame\tt\t1\t-\t10x10\t-\topen\t-\t-\n")).0,
        2
    );
    // No other line is known.
    let (line, said) = wrong(&format!("{head}\n{frame}node\tthing\n"));
    assert_eq!(
        (line, said.as_str()),
        (
            4,
            "line 4: a line begins `frame`, `part` or `#`, and this begins `node`"
        )
    );
    // A page has a name.
    assert_eq!(wrong(frame).0, 1);
    assert_eq!(wrong("").0, 0);
}

#[test]
fn a_frame_is_found_by_its_path_its_room_and_exactly_what_is_said_of_it() {
    let page = Page::read(pages::SETTINGS).expect("the page reads");
    // The page is drawn once in each room, and each frame says its stage.
    let view = page
        .frame(
            Some("settings-view"),
            Size::new(700.0, 800.0),
            &[("Stage", "3")],
        )
        .expect("one frame");
    assert_eq!(view.stage, Some(3));

    // The setting row is drawn in a card and in a panel in the same room,
    // and each frame says its stage and its place. All of it is asked for,
    // in any order. In this room it is drawn three times more, in a card in three
    // of its states, and each of those frames says its state as well: so
    // a stage and a place are exactly what is said of the first two only.
    let room = Size::new(520.0, 58.0);
    let card = page
        .frame(
            Some("setting-row"),
            room,
            &[("Stage", "1"), ("Place", "Card")],
        )
        .expect("one frame");
    let panel = page
        .frame(
            Some("setting-row"),
            room,
            &[("Place", "Panel"), ("Stage", "1")],
        )
        .expect("one frame");
    assert_eq!(
        card.part("setting-row/label").map(|label| label.bounds.x),
        Some(24.0)
    );
    assert_eq!(
        panel.part("setting-row/label").map(|label| label.bounds.x),
        Some(8.0)
    );

    // A frame of which more is said than is asked for is not found, and
    // the error says what is said of each frame drawn there.
    let fewer = page
        .frame(Some("setting-row"), room, &[("Place", "Card")])
        .expect_err("no frame");
    assert_eq!(
        fewer.to_string(),
        "page `View: Settings` has no frame `setting-row` of 520x58 of which exactly \
         `Place=Card` is said; of those drawn there is said `Stage=1;Place=Card`, \
         `Stage=1;Place=Panel`, `Stage=1;Place=Card;State=Unlinked`, \
         `Stage=1;Place=Card;State=Highlighted`, `Stage=1;Place=Card;State=Searched`"
    );
    assert!(page.frame(Some("setting-row"), room, &[]).is_err());
    // Nor is one of which something else is said, or less.
    for with in [
        &[("Stage", "1"), ("Place", "Window")][..],
        &[("Stage", "2"), ("Place", "Card")],
        &[("Stage", "1"), ("Place", "Card"), ("open", "Agents")],
    ] {
        assert!(
            page.frame(Some("setting-row"), room, with).is_err(),
            "{with:?}"
        );
    }
    // No frame at that path in that room: the error has nothing to list.
    let none = page.frame(None, room, &[]).expect_err("no frame");
    assert_eq!(
        none.to_string(),
        "page `View: Settings` has no frame `-` of 520x58 of which exactly nothing is said"
    );
    assert!(
        page.frame(
            Some("settings-view"),
            Size::new(700.0, 801.0),
            &[("Stage", "3")]
        )
        .is_err()
    );

    // Facts are asked for as variant properties are, and with them. One
    // frame is told from its neighbour only by having one fact fewer, and
    // one by having none.
    let panels = Page::read(
        "# page\tP\n\
         frame\tpanel\t-\t-\t300x400\t-\topen=Shared\t-\t-\n\
         part\tpanel/first\t0\t0\t1\t1\t-\t-\n\
         frame\tpanel\t-\t-\t300x400\t-\topen=Shared;waiting=1\t-\t-\n\
         part\tpanel/second\t0\t0\t1\t1\t-\t-\n\
         frame\tpanel\t-\t-\t300x400\t-\t-\t-\t-\n\
         part\tpanel/third\t0\t0\t1\t1\t-\t-\n\
         frame\tpanel\t-\t-\t300x400\tPlace=Side\topen=Shared\t-\t-\n\
         part\tpanel/fourth\t0\t0\t1\t1\t-\t-\n",
    )
    .expect("the page reads");
    let room = Size::new(300.0, 400.0);
    let found = |with: &[(&str, &str)]| {
        panels
            .frame(Some("panel"), room, with)
            .map(|frame| frame.parts.last().map(|part| part.path.clone()))
            .map_err(|none| none.to_string())
    };
    assert_eq!(
        found(&[("open", "Shared")]),
        Ok(Some("panel/first".to_owned()))
    );
    assert_eq!(
        found(&[("waiting", "1"), ("open", "Shared")]),
        Ok(Some("panel/second".to_owned()))
    );
    assert_eq!(found(&[]), Ok(Some("panel/third".to_owned())));
    assert_eq!(
        found(&[("open", "Shared"), ("Place", "Side")]),
        Ok(Some("panel/fourth".to_owned()))
    );
    assert_eq!(
        found(&[("waiting", "1")]),
        Err(
            "page `P` has no frame `panel` of 300x400 of which exactly `waiting=1` is said; of \
             those drawn there is said `open=Shared`, `open=Shared;waiting=1`, nothing, \
             `Place=Side;open=Shared`"
                .to_owned()
        )
    );
}

// The comparison.

/// What a view of `thing` is built to have that the frame does not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// Nothing: the view the frame draws.
    Nothing,
    /// The stage the frame draws is the view's first, where the frame
    /// says the second.
    FirstStage,
    /// The stage is at another level.
    AtMild,
    /// The mark has no name.
    MarkUnnamed,
    /// The spacer has a name.
    SpacerNamed,
    /// The control is wider.
    ControlWider,
    /// The row has another kind.
    RowDense,
    /// The label is fixed.
    LabelFixed,
    /// The label shrinks and does not grow.
    LabelDoesNotGrow,
    /// The label's floor is another measure.
    LabelFloorOther,
    /// The label's floor is no named measure.
    LabelFloorInCharacters,
    /// The list has no cap.
    ListWithoutCap,
    /// The list's cap is another measure.
    ListCapOther,
    /// The list has an upper end, so it takes the height it needs.
    ListUpTo,
    /// The list ranges from four lines.
    ListFromFour,
    /// The box ranges up to ten lines.
    BoxUpToTen,
    /// The box scrolls sideways.
    BoxSideways,
    /// The strip does not scroll.
    StripDoesNotScroll,
    /// The mark, of which the frame says no word, grows.
    MarkGrows,
    /// What is in the strip, of which the frame says no word, is a
    /// scroller.
    LongScrolls,
    /// The row is a wrap.
    RowWraps,
}

fn thing(change: Change) -> View<'static, ()> {
    use crate::view::Extent;
    let is = |other: Change| change == other;

    let label = block(200.0, 20.0);
    let label = match change {
        Change::LabelFixed => label.fixed(),
        Change::LabelDoesNotGrow => label.shrinks_to(measures::LABEL),
        Change::LabelFloorOther => label.shrinks_to(named::WIDE_CARD).grows(),
        Change::LabelFloorInCharacters => label.shrinks_to(Extent::characters(10)).grows(),
        _ => label.shrinks_to(measures::LABEL).grows(),
    };
    let spacer = block(6.0, 6.0);
    let spacer = if is(Change::SpacerNamed) {
        spacer.named("spacer")
    } else {
        spacer.into_part()
    };
    let control = block(if is(Change::ControlWider) { 50.0 } else { 40.0 }, 20.0);
    let mark = block(10.0, 10.0);
    let mark = match change {
        Change::MarkUnnamed => mark.into_part(),
        Change::MarkGrows => mark.grows().named("mark"),
        _ => mark.named("mark"),
    };
    let kind = if is(Change::RowDense) {
        Kind::DenseRow
    } else {
        Kind::ListRow
    };

    let content = column(Kind::GroupSeparate, [block(50.0, 500.0).named("tall")]).named("content");
    let list = scroller(content).ranges_from(Extent::lines(match change {
        Change::ListFromFour => 4,
        _ => 3,
    }));
    let list = if is(Change::ListUpTo) {
        list.up_to(Extent::lines(20))
    } else {
        list
    };
    let list = match change {
        Change::ListWithoutCap => list.grows(),
        Change::ListCapOther => list.grows().caps_at(measures::LABEL),
        _ => list.grows().caps_at(named::WIDE_CARD),
    };

    let long: Part<'static, ()> = if is(Change::LongScrolls) {
        scroller(block(900.0, 20.0)).named("long")
    } else {
        block(900.0, 20.0).named("long")
    };
    let strip = if is(Change::StripDoesNotScroll) {
        row(Kind::Toolbar, [block(90.0, 20.0).named("long")]).named("strip")
    } else {
        sideways(long).named("strip")
    };

    let bx = if is(Change::BoxSideways) {
        sideways(block(50.0, 30.0)).named("box")
    } else {
        scroller(block(50.0, 30.0))
            .ranges_from(Extent::lines(2))
            .up_to(Extent::lines(if is(Change::BoxUpToTen) { 10 } else { 12 }))
            .named("box")
    };

    let in_the_row = [label.named("label"), spacer, control.named("control"), mark];
    let whole = column(
        Kind::Page,
        [
            if is(Change::RowWraps) {
                wrap(kind, in_the_row)
            } else {
                row(kind, in_the_row)
            }
            .named("row"),
            list.named("list"),
            strip,
            bx,
        ],
    )
    .named("thing");

    // The frame draws the second stage: the first is too wide for any room
    // here.
    let too_wide: Part<'static, ()> = block(5000.0, 20.0).into_part();
    match change {
        Change::FirstStage => stages(Vec::<Part<'static, ()>>::new(), whole),
        Change::AtMild => stages([Stage::from(too_wide)], whole.at(Level::Mild)),
        _ => stages([too_wide], whole),
    }
}

/// The room `thing` is drawn in.
const ROOM: Size = Size::new(400.0, 300.0);

/// What the frame says of each part of `thing`: its kind and its words.
const SAID: [(&str, &str, &str); 11] = [
    ("thing", "Page", "height=ranges"),
    ("thing/row", "ListRow", "share=grows"),
    (
        "thing/row/label",
        "-",
        "floor=label;grows=true;share=shrinks",
    ),
    ("thing/row/control", "-", "share=fixed"),
    ("thing/row/mark", "-", "-"),
    (
        "thing/list",
        "-",
        "cap=wide card;floorHeight=3 lines;height=ranges;overflow=scrolls;share=grows",
    ),
    ("thing/list/content", "GroupSeparate", "-"),
    ("thing/list/content/tall", "-", "-"),
    ("thing/strip", "-", "overflow=scrolls sideways"),
    ("thing/strip/long", "-", "-"),
    (
        "thing/box",
        "-",
        "capHeight=12 lines;floorHeight=2 lines;overflow=scrolls",
    ),
];

/// The frame's text: what is said of each part, with the boxes of the view
/// built to match.
fn frame_text() -> String {
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let boxes = shown.boxes();
    let mut text = String::from("# page\tView: Thing\n");
    for (path, kind, layout) in SAID {
        if path == "thing" {
            text.push_str(&format!(
                "frame\tthing\t2\tPreferred\t400x300\t-\t-\t{kind}\t{layout}\n"
            ));
            continue;
        }
        let bounds = boxes
            .iter()
            .find(|(named, _)| named == path)
            .map(|(_, bounds)| *bounds)
            .expect("the view built to match names the part");
        text.push_str(&format!(
            "part\t{path}\t{}\t{}\t{}\t{}\t{kind}\t{layout}\n",
            bounds.x, bounds.y, bounds.width, bounds.height
        ));
    }
    text
}

fn frame_of(text: &str) -> Frame {
    let page = Page::read(text).expect("the frame's text reads");
    page.frame(Some("thing"), ROOM, &[])
        .expect("one frame")
        .clone()
}

/// The differences of a view of `thing` from the frame.
fn differences(change: Change) -> Vec<Difference> {
    let renderer = renderer();
    let shown = thing(change).shown(&renderer, ROOM);
    compare(&shown, &frame_of(&frame_text()))
}

/// The differences that are not boxes, as their lines: a change to one
/// part moves the parts beside it, and what a test is about is the rest.
fn lines_but_boxes(change: Change) -> Vec<String> {
    differences(change)
        .iter()
        .filter(|difference| difference.what != What::Box)
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_view_built_to_match_its_frame_has_no_difference() {
    // The frame is the view's own root in the whole room, and every part
    // is found by its path, through the scroller and the strip.
    let frame = frame_of(&frame_text());
    assert_eq!(frame.parts.len(), SAID.len());
    assert_eq!(differences(Change::Nothing), []);
}

#[test]
fn the_stage_and_the_level_are_compared_where_the_frame_gives_them() {
    assert_eq!(
        lines_but_boxes(Change::FirstStage),
        ["thing: stage: the spec says 2, the view shows 1"]
    );
    assert_eq!(
        lines_but_boxes(Change::AtMild),
        ["thing: level: the spec says Preferred, the view shows Mild"]
    );
    assert_eq!(differences(Change::FirstStage).len(), 1);
    assert_eq!(differences(Change::AtMild).len(), 1);

    // A frame whose stage is `-` is compared without it, and likewise its
    // level.
    let renderer = renderer();
    let text = frame_text().replace("\t2\tPreferred\t", "\t-\t-\t");
    for change in [Change::FirstStage, Change::AtMild] {
        let shown = thing(change).shown(&renderer, ROOM);
        assert_eq!(compare(&shown, &frame_of(&text)), []);
    }
}

#[test]
fn the_paths_are_compared_both_ways() {
    let only_in_spec = differences(Change::MarkUnnamed);
    assert_eq!(only_in_spec.len(), 1, "{only_in_spec:?}");
    assert_eq!(only_in_spec[0].path, "thing/row/mark");
    assert_eq!(only_in_spec[0].what, What::OnlyInSpec);
    assert!(
        only_in_spec[0]
            .to_string()
            .ends_with(", the view shows nothing"),
        "{}",
        only_in_spec[0]
    );

    let only_in_view = differences(Change::SpacerNamed);
    assert_eq!(only_in_view.len(), 1, "{only_in_view:?}");
    assert_eq!(only_in_view[0].what, What::OnlyInView);
    assert!(
        only_in_view[0].to_string().starts_with(
            "thing/row/spacer: only in the view: the spec says nothing, the view shows "
        ),
        "{}",
        only_in_view[0]
    );
    assert!(only_in_view[0].to_string().ends_with(" 6x6"));
}

#[test]
fn a_box_is_compared_to_half_a_pixel() {
    // The control is 10 wider: it and the label it takes the width from
    // have other boxes, and nothing else differs.
    let boxes = differences(Change::ControlWider);
    let renderer = renderer();
    let drawn = frame_of(&frame_text());
    let control = drawn.part("thing/row/control").expect("the control").bounds;
    assert_eq!(
        boxes
            .iter()
            .map(|difference| (difference.path.as_str(), &difference.what))
            .collect::<Vec<_>>(),
        [
            ("thing/row/label", &What::Box),
            ("thing/row/control", &What::Box)
        ]
    );
    assert_eq!(
        boxes[1].to_string(),
        format!(
            "thing/row/control: box: the spec says {}, the view shows {}",
            bounds(control),
            bounds(Rectangle {
                x: control.x - 10.0,
                width: 50.0,
                ..control
            })
        )
    );

    // Half a pixel either way is the same box, in each of the four
    // numbers, and more is not.
    let at = Rectangle {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    for near in [
        Rectangle { x: 10.5, ..at },
        Rectangle { y: 19.5, ..at },
        Rectangle { width: 30.5, ..at },
        Rectangle { height: 39.5, ..at },
    ] {
        assert!(same_box(at, near), "{near:?}");
    }
    for far in [
        Rectangle { x: 10.6, ..at },
        Rectangle { y: 19.4, ..at },
        Rectangle { width: 30.6, ..at },
        Rectangle { height: 39.4, ..at },
    ] {
        assert!(!same_box(at, far), "{far:?}");
    }
    // A part drawn elsewhere is one difference, and its own.
    let moved = frame_text().replace("part\tthing/row/mark\t", "part\tthing/row/mark\t1");
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    assert_eq!(compare(&shown, &frame_of(&moved)).len(), 1);
}

#[test]
fn a_kind_is_compared_where_the_frame_gives_one() {
    assert_eq!(
        lines_but_boxes(Change::RowDense),
        ["thing/row: kind: the spec says ListRow, the view shows DenseRow"]
    );
    // A part that has no space of a kind: the view's side says what it
    // is. And a kind the kit does not have is a difference like any other.
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let text = frame_text()
        .replace("\t-\tshare=fixed", "\tCard\tshare=fixed")
        .replace("\tGroupSeparate\t", "\tSettingsCard\t");
    let lines: Vec<String> = compare(&shown, &frame_of(&text))
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        [
            "thing/row/control: kind: the spec says Card, the view shows none (a component)",
            "thing/list/content: kind: the spec says SettingsCard, the view shows GroupSeparate",
        ]
    );
}

#[test]
fn the_sharing_words_are_compared_with_what_the_part_does() {
    // `share` and `grows` are one statement; the floor is another word.
    // The row was told nothing and grows as its label does, which is what
    // the frame says of it (`share=grows`, in the view built to match): a
    // row whose label does not grow shows no sharing word.
    assert_eq!(
        lines_but_boxes(Change::LabelFixed),
        [
            "thing/row: share: the spec says grows, the view shows no sharing word (a row)",
            "thing/row/label: share: the spec says shrinks, and grows, the view shows fixed (a \
             component)",
            "thing/row/label: floor: the spec says label, the view shows no floor",
        ]
    );
    assert_eq!(
        lines_but_boxes(Change::LabelDoesNotGrow),
        [
            "thing/row: share: the spec says grows, the view shows no sharing word (a row)",
            "thing/row/label: share: the spec says shrinks, and grows, the view shows shrinks (a \
             component)"
        ]
    );
    // A floor and a cap are compared by the measure's name.
    assert_eq!(
        lines_but_boxes(Change::LabelFloorOther),
        ["thing/row/label: floor: the spec says label, the view shows WIDE_CARD"]
    );
    let in_characters = lines_but_boxes(Change::LabelFloorInCharacters);
    assert_eq!(in_characters.len(), 1, "{in_characters:?}");
    assert!(
        in_characters[0]
            .starts_with("thing/row/label: floor: the spec says label, the view shows a floor of ")
            && in_characters[0].ends_with(" px that is no named measure"),
        "{in_characters:?}"
    );
    assert_eq!(
        lines_but_boxes(Change::ListWithoutCap),
        ["thing/list: cap: the spec says wide card, the view shows no cap"]
    );
    assert_eq!(
        lines_but_boxes(Change::ListCapOther),
        ["thing/list: cap: the spec says wide card, the view shows LABEL"]
    );
    // The names: case, and the three ways to part two words.
    assert!(same_measure("wide card", "WIDE_CARD"));
    assert!(same_measure("wide-card", "Wide Card"));
    assert!(!same_measure("wide card", "WIDECARD"));
    assert!(!same_measure("card", "WIDE_CARD"));
}

#[test]
fn a_floor_and_a_cap_are_compared_both_ways_where_the_frame_gives_a_share() {
    let renderer = renderer();
    let lines = |change: Change, text: String| -> Vec<String> {
        compare(&thing(change).shown(&renderer, ROOM), &frame_of(&text))
            .iter()
            .filter(|difference| difference.what != What::Box)
            .map(ToString::to_string)
            .collect()
    };
    let none: [&str; 0] = [];
    let text = frame_text();

    // The frame says how the label shares and gives it no floor: the
    // floor the view writes is a difference, by its measure's name or, for
    // a floor that is no named measure, by its pixels.
    let without_floor = text.replace(
        "floor=label;grows=true;share=shrinks",
        "grows=true;share=shrinks",
    );
    assert_eq!(
        lines(Change::Nothing, without_floor.clone()),
        ["thing/row/label: floor: the spec says no floor, the view shows LABEL"]
    );
    let in_characters = lines(Change::LabelFloorInCharacters, without_floor);
    assert_eq!(in_characters.len(), 1, "{in_characters:?}");
    assert!(
        in_characters[0].starts_with(
            "thing/row/label: floor: the spec says no floor, the view shows a floor of "
        ) && in_characters[0].ends_with(" px that is no named measure"),
        "{in_characters:?}"
    );
    // The list likewise, with its cap.
    let without_cap = text.replace("cap=wide card;floorHeight", "floorHeight");
    assert_eq!(
        lines(Change::Nothing, without_cap.clone()),
        ["thing/list: cap: the spec says no cap, the view shows WIDE_CARD"]
    );
    // Neither side has one: no difference.
    assert_eq!(lines(Change::ListWithoutCap, without_cap), none);

    // A frame that does not say how a part shares has not described its
    // width, and its silence about a floor and a cap says nothing.
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace("floor=label;grows=true;share=shrinks", "grows=true")
        ),
        none
    );
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace(
                "cap=wide card;floorHeight=3 lines;height=ranges;overflow=scrolls;share=grows",
                "floorHeight=3 lines;height=ranges;overflow=scrolls"
            )
        ),
        none
    );
}

#[test]
fn the_height_words_are_compared_with_what_the_part_does() {
    // A list with an upper end takes the height it needs, and so does the
    // column that holds it: what the part does, not only what was written
    // on it.
    assert_eq!(
        lines_but_boxes(Change::ListUpTo),
        [
            "thing: height: the spec says ranges, the view shows takes the height it needs",
            "thing/list: height: the spec says ranges, the view shows takes the height it needs",
        ]
    );
    let from_four = lines_but_boxes(Change::ListFromFour);
    assert_eq!(from_four.len(), 1, "{from_four:?}");
    assert!(
        from_four[0].starts_with("thing/list: floorHeight: the spec says 3 lines, the view shows ")
            && from_four[0].ends_with(" px"),
        "{from_four:?}"
    );
    let up_to_ten = lines_but_boxes(Change::BoxUpToTen);
    assert_eq!(up_to_ten.len(), 1, "{up_to_ten:?}");
    assert!(
        up_to_ten[0].starts_with("thing/box: capHeight: the spec says 12 lines, the view shows ")
            && up_to_ten[0].ends_with(" px"),
        "{up_to_ten:?}"
    );
    assert_eq!(
        lines_but_boxes(Change::BoxSideways),
        [
            "thing/box: capHeight: the spec says 12 lines, the view shows no most height (a \
             strip that scrolls sideways)",
            "thing/box: floorHeight: the spec says 2 lines, the view shows no least height (a \
             strip that scrolls sideways)",
            "thing/box: overflow: the spec says scrolls, the view shows scrolls sideways",
        ]
    );
    assert_eq!(
        lines_but_boxes(Change::StripDoesNotScroll),
        ["thing/strip: overflow: the spec says scrolls sideways, the view shows does not scroll"]
    );
    // `height=fixed` is the other value: the list, which ranges, is not.
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let text = frame_text().replace("height=ranges;overflow", "height=fixed;overflow");
    let lines: Vec<String> = compare(&shown, &frame_of(&text))
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        ["thing/list: height: the spec says fixed, the view shows takes the height it is given"]
    );
}

#[test]
fn a_part_the_frame_says_no_word_of_is_fixed_unless_it_holds_parts() {
    // The list's content has no word: it holds parts, and the view built
    // to match has no difference (above), though nothing was said of its
    // width. A component with no word must be fixed.
    assert_eq!(
        lines_but_boxes(Change::MarkGrows),
        [
            "thing/row/mark: share: the spec says no word, which is fixed, the view shows fixed, \
             and grows (a component)"
        ]
    );
    // And it takes the height it needs: a scroller does not.
    assert_eq!(
        lines_but_boxes(Change::LongScrolls),
        [
            "thing/strip/long: share: the spec says no word, which is fixed, the view shows no \
             sharing word (a scroller)",
            "thing/strip/long: height: the spec says no word, which is the height it needs, the \
             view shows takes the height it is given",
        ]
    );
}

#[test]
fn a_word_and_a_value_the_comparison_does_not_know_are_differences() {
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let lines = |text: String| -> Vec<String> {
        compare(&shown, &frame_of(&text))
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let text = frame_text();
    // A word that is not known, also on a part with no other word.
    assert_eq!(
        lines(text.replace("\tGroupSeparate\t-", "\tGroupSeparate\tmargins=wide")),
        ["thing/list/content: margins: the spec says wide, a word the comparison does not know"]
    );
    assert_eq!(
        lines(text.replace("share=fixed", "share=fixed;width=16")),
        ["thing/row/control: width: the spec says 16, a word the comparison does not know"]
    );
    // A value that is not known, for each word that is.
    for (written, with, line) in [
        (
            "share=fixed",
            "share=sometimes",
            "thing/row/control: share: the spec says sometimes, a value the comparison does not \
             know",
        ),
        (
            "grows=true",
            "grows=yes",
            "thing/row/label: grows: the spec says yes, a value the comparison does not know",
        ),
        (
            "height=ranges;overflow",
            "height=as last dragged;overflow",
            "thing/list: height: the spec says as last dragged, a value the comparison does not \
             know",
        ),
        (
            "floorHeight=3 lines",
            "floorHeight=reading",
            "thing/list: floorHeight: the spec says reading, a value the comparison does not know",
        ),
        (
            "capHeight=12 lines",
            "capHeight=preferred",
            "thing/box: capHeight: the spec says preferred, a value the comparison does not know",
        ),
        (
            "overflow=scrolls sideways",
            "overflow=clips",
            "thing/strip: overflow: the spec says clips, a value the comparison does not know",
        ),
        (
            "share=fixed",
            "ownRoot=perhaps;share=fixed",
            "thing/row/control: ownRoot: the spec says perhaps, a value the comparison does not \
             know",
        ),
        (
            "share=fixed",
            "share=fixed;structure=grid",
            "thing/row/control: structure: the spec says grid, a value the comparison does not \
             know",
        ),
    ] {
        assert_eq!(lines(text.replace(written, with)), [line], "{with}");
    }
}

// A component with stages of its own, and its frame.

/// A component as its own frame draws it: an own root named `reading`, the
/// one stage of a view. By the width it is given it is a row of the kind
/// ListRow round a part 300 wide, a column of the kind Toolbar round one
/// 200 wide, or last that part alone, 20 wide.
fn reading() -> View<'static, ()> {
    let own = own_root(
        [
            row(Kind::ListRow, [block(300.0, 10.0).named("wide")]),
            column(Kind::Toolbar, [block(200.0, 10.0).named("middle")]),
        ],
        block(20.0, 10.0).named("narrow"),
    );
    stages(Vec::<Part<'static, ()>>::new(), own.named("reading"))
}

/// The differences of `reading` in a room `width` wide from a frame that
/// draws it there, in `stage` (as the design counts), of `kind`, with
/// `layout` for its words. The frame's parts are those of the view, with
/// no kind and no word.
fn reading_differs(width: f32, stage: usize, kind: &str, layout: &str) -> Vec<String> {
    let renderer = renderer();
    // A component's frame is as high as the component is at that width.
    let height = reading()
        .shown(&renderer, Size::new(width, 100.0))
        .boxes()
        .first()
        .map(|(_, bounds)| bounds.height)
        .expect("the view names its root");
    let room = Size::new(width, height);
    let shown = reading().shown(&renderer, room);
    let mut text = format!(
        "# page\tP\nframe\treading\t{stage}\tPreferred\t{width}x{height}\t-\t-\t{kind}\t{layout}\n"
    );
    for (path, bounds) in shown.boxes() {
        if path != "reading" {
            text.push_str(&format!(
                "part\t{path}\t{}\t{}\t{}\t{}\t-\t-\n",
                bounds.x, bounds.y, bounds.width, bounds.height
            ));
        }
    }
    let page = Page::read(&text).expect("the frame's text reads");
    let frame = page
        .frame(Some("reading"), room, &[])
        .expect("the one frame");
    compare(&shown, frame)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_frame_whose_path_is_an_own_root_is_compared_on_the_own_roots_stage() {
    // The view round the own root has one stage, in every room; the stage
    // the frame draws is the own root's, which changes with the width.
    let none: [&str; 0] = [];
    assert_eq!(reading_differs(900.0, 1, "ListRow", "ownRoot=true"), none);
    assert_eq!(reading_differs(280.0, 2, "Toolbar", "ownRoot=true"), none);
    assert_eq!(reading_differs(100.0, 3, "-", "ownRoot=true"), none);
    assert_eq!(
        reading_differs(280.0, 1, "Toolbar", "ownRoot=true"),
        ["reading: stage: the spec says 1, the view shows 2"]
    );
    assert_eq!(
        reading_differs(100.0, 2, "-", "ownRoot=true"),
        ["reading: stage: the spec says 2, the view shows 3"]
    );
    // An own root that is not the frame's own part does not give the
    // frame its stage. Here the frame's part is a column that holds the
    // own root, in a view that shows its second stage while the own root
    // is in its first: the frame is compared on the view's stage.
    let renderer = renderer();
    let holding = || {
        let own = own_root(
            [row(Kind::ListRow, [block(300.0, 10.0).into()])],
            block(20.0, 10.0).into_part(),
        );
        let too_wide: Part<'static, ()> = block(5000.0, 20.0).into_part();
        stages(
            [too_wide],
            column(Kind::Page, [own.named("reading")]).named("page"),
        )
    };
    let room = Size::new(900.0, 100.0);
    let shown = holding().shown(&renderer, room);
    let stages_differing = |stage: usize| -> Vec<String> {
        let text = format!("# page\tP\nframe\tpage\t{stage}\t-\t900x100\t-\t-\t-\t-\n");
        let page = Page::read(&text).expect("the frame's text reads");
        compare(&shown, &page.frames[0])
            .iter()
            .filter(|difference| difference.what == What::Stage)
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(stages_differing(2), none);
    assert_eq!(
        stages_differing(1),
        ["page: stage: the spec says 1, the view shows 2"]
    );
}

/// The differences of a page that holds the component of [`reading`] as
/// its part `row`, in a room `width` wide, from a frame that draws it
/// there and says `layout` of the row. The frame gives no stage of its
/// own, the row's box is the view's, and the page's box, which is not the
/// whole room, is left out.
fn held_differs(width: f32, layout: &str) -> Vec<String> {
    let renderer = renderer();
    let own = own_root(
        [
            row(Kind::ListRow, [block(300.0, 10.0).into()]),
            column(Kind::Toolbar, [block(200.0, 10.0).into()]),
        ],
        block(20.0, 10.0).into_part(),
    );
    let view: View<'static, ()> = stages(
        Vec::<Part<'static, ()>>::new(),
        column(Kind::Page, [own.named("row")]).named("page"),
    );
    let room = Size::new(width, 100.0);
    let shown = view.shown(&renderer, room);
    let mut text = format!("# page\tP\nframe\tpage\t-\t-\t{width}x100\t-\t-\t-\t-\n");
    for (path, bounds) in shown.boxes() {
        if path == "page/row" {
            text.push_str(&format!(
                "part\t{path}\t{}\t{}\t{}\t{}\t-\t{layout}\n",
                bounds.x, bounds.y, bounds.width, bounds.height
            ));
        }
    }
    let page = Page::read(&text).expect("the frame's text reads");
    let frame = page.frame(Some("page"), room, &[]).expect("the one frame");
    assert_eq!(frame.parts.len(), 2, "the row is named and has a box");
    compare(&shown, frame)
        .iter()
        .filter(|difference| difference.what != What::Box)
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_parts_stage_is_compared_with_the_stage_its_own_root_shows() {
    let none: [&str; 0] = [];
    // A component drawn inside a view's frame says the stage it is drawn
    // in there, counted from 1. The view's part is an own root, and the
    // stage it chose in its own room is the one compared.
    assert_eq!(held_differs(900.0, "ownRoot=true;stage=1"), none);
    assert_eq!(held_differs(320.0, "ownRoot=true;stage=2"), none);
    assert_eq!(held_differs(150.0, "ownRoot=true;stage=3"), none);
    assert_eq!(
        held_differs(320.0, "ownRoot=true;stage=1"),
        ["page/row: stage: the spec says 1, the view shows 2"]
    );
    assert_eq!(
        held_differs(150.0, "stage=2"),
        ["page/row: stage: the spec says 2, the view shows 3"]
    );
    assert_eq!(
        held_differs(900.0, "stage=0"),
        ["page/row: stage: the spec says 0, the view shows 1"]
    );
    // The word on a component's own frame is compared like any other,
    // beside the frame's own stage.
    assert_eq!(
        reading_differs(280.0, 2, "Toolbar", "ownRoot=true;stage=2"),
        none
    );
    assert_eq!(
        reading_differs(280.0, 2, "Toolbar", "ownRoot=true;stage=3"),
        ["reading: stage: the spec says 3, the view shows 2"]
    );
    // A stage is a whole number.
    assert_eq!(
        held_differs(900.0, "stage=first"),
        ["page/row: stage: the spec says first, a value the comparison does not know"]
    );

    // A part that is no own root in the view has no stage, and the word
    // on it is a difference.
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let lines: Vec<String> = compare(
        &shown,
        &frame_of(&frame_text().replace("share=fixed", "share=fixed;stage=1")),
    )
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        lines,
        ["thing/row/control: stage: the spec says 1, the view shows no stage (a component)"]
    );
}

#[test]
fn an_own_root_answers_with_the_kind_of_the_stage_it_shows() {
    // The frame of a component gives the kind of the stage it draws: the
    // own root has no space of its own, and the stage it shows has.
    assert_eq!(
        reading_differs(280.0, 2, "ListRow", "ownRoot=true"),
        ["reading: kind: the spec says ListRow, the view shows Toolbar"]
    );
    assert_eq!(
        reading_differs(900.0, 1, "Toolbar", "ownRoot=true"),
        ["reading: kind: the spec says Toolbar, the view shows ListRow"]
    );
    // The last stage is a component, which has no space of a kind: the
    // view's side says what the own root is and what it shows.
    assert_eq!(
        reading_differs(100.0, 3, "Toolbar", "ownRoot=true"),
        [
            "reading: kind: the spec says Toolbar, the view shows none (an own root, which shows a \
          component)"
        ]
    );
}

#[test]
fn own_root_and_structure_are_words_the_comparison_knows() {
    // `ownRoot` says whether the part is an own root.
    assert_eq!(
        reading_differs(280.0, 2, "Toolbar", "ownRoot=false"),
        ["reading: ownRoot: the spec says false, the view shows an own root"]
    );
    let renderer = renderer();
    let lines = |change: Change, text: String| -> Vec<String> {
        compare(&thing(change).shown(&renderer, ROOM), &frame_of(&text))
            .iter()
            .filter(|difference| difference.what != What::Box)
            .map(ToString::to_string)
            .collect()
    };
    let none: [&str; 0] = [];
    let text = frame_text();
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace("\tGroupSeparate\t-", "\tGroupSeparate\townRoot=true")
        ),
        ["thing/list/content: ownRoot: the spec says true, the view shows a column"]
    );
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace("\tGroupSeparate\t-", "\tGroupSeparate\townRoot=false")
        ),
        none
    );

    // `structure` says how the part puts its parts: `row`, `column` or
    // `wrap`.
    let wrapping = text.replace(
        "\tListRow\tshare=grows",
        "\tListRow\tshare=grows;structure=wrap",
    );
    assert_eq!(lines(Change::RowWraps, wrapping.clone()), none);
    assert_eq!(
        lines(Change::Nothing, wrapping),
        ["thing/row: structure: the spec says wrap, the view shows a row"]
    );
    assert_eq!(
        lines(
            Change::RowWraps,
            text.replace(
                "\tListRow\tshare=grows",
                "\tListRow\tshare=grows;structure=row"
            )
        ),
        ["thing/row: structure: the spec says row, the view shows a wrap"]
    );
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace("\tGroupSeparate\t-", "\tGroupSeparate\tstructure=column")
        ),
        none
    );
    // A component puts no parts.
    assert_eq!(
        lines(
            Change::Nothing,
            text.replace("share=fixed", "share=fixed;structure=row")
        ),
        ["thing/row/control: structure: the spec says row, the view shows a component"]
    );
    // An own root answers with the stage it shows, as for its kind.
    assert_eq!(
        reading_differs(280.0, 2, "Toolbar", "ownRoot=true;structure=column"),
        none
    );
    assert_eq!(
        reading_differs(900.0, 1, "ListRow", "ownRoot=true;structure=column"),
        ["reading: structure: the spec says column, the view shows an own root, which shows a row"]
    );
}

#[test]
fn a_scroller_answers_with_the_kind_of_what_it_scrolls() {
    // In a drawing the frame that scrolls and its content are one frame,
    // and the frame's kind is the content's: the list scrolls a column of
    // the kind GroupSeparate.
    let renderer = renderer();
    let shown = thing(Change::Nothing).shown(&renderer, ROOM);
    let lines = |text: String| -> Vec<String> {
        compare(&shown, &frame_of(&text))
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let none: [&str; 0] = [];
    let text = frame_text();
    let on_the_list =
        |kind: &str| text.replace("\t-\tcap=wide card", &format!("\t{kind}\tcap=wide card"));
    assert_eq!(lines(on_the_list("GroupSeparate")), none);
    assert_eq!(
        lines(on_the_list("Page")),
        ["thing/list: kind: the spec says Page, the view shows GroupSeparate"]
    );
    // A strip likewise; this one scrolls a component, which has no kind.
    assert_eq!(
        lines(text.replace(
            "\t-\toverflow=scrolls sideways",
            "\tToolbar\toverflow=scrolls sideways"
        )),
        [
            "thing/strip: kind: the spec says Toolbar, the view shows none (a strip that scrolls \
          sideways, which shows a component)"
        ]
    );
    // And the arrangement is read as the kind is.
    assert_eq!(
        lines(text.replace("cap=wide card", "cap=wide card;structure=column")),
        none
    );
    assert_eq!(
        lines(text.replace("cap=wide card", "cap=wide card;structure=wrap")),
        [
            "thing/list: structure: the spec says wrap, the view shows a scroller, which shows a \
          column"
        ]
    );
}
