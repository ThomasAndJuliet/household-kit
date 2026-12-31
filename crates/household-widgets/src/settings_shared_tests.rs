// SPDX-License-Identifier: GPL-3.0-only

//! The row of a setting that follows a shared value, or does not
//! (`SettingRow::shared`): that a turn of its chain moves nothing, where its
//! parts stand in a card, and what each of them sends.

use super::filter::Filter;
use super::tests::reset_words;
use super::*;
use crate::spacing::{SPACE_S, SPACE_XXS, SPACE_XXXS};
use crate::test_renderer::renderer;
use crate::view::choice::numbered;
use crate::view::part_tests::{block, named, round_the_picture};
use crate::view::{Dropdown, View, stages};
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Rectangle, Size, mouse};
use std::time::Instant;

/// The room beside a row, between its parts by what is seen of them, and the
/// width that is seen of a chain
const SIDE: f32 = 24.0;
const APART: f32 = 24.0;
const PICTURE: f32 = 16.0;

/// How far a chain's box reaches past its picture
fn round_the_chain() -> f32 {
    round_the_picture(toggle_height())
}

const LEFT: mouse::Button = mouse::Button::Left;
const RIGHT: mouse::Button = mouse::Button::Right;

/// The words of a shared setting, and a drawing for each of the two icons that
/// a row asks an application for
pub(crate) fn shared_words() -> SharedWords {
    fn find_icon(name: &'static str) -> icon::Handle {
        let svg: &[u8] = match name {
            "link-symbolic" => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 7h14v2H1z"/></svg>"#,
            "link-broken-symbolic" => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 7h5v2H1zM10 7h5v2h-5z"/></svg>"#,
            other => panic!("a row asks for no icon called {other}"),
        };
        icon::from_svg_bytes(svg).symbolic(true)
    }
    SharedWords {
        use_shared: "Use shared".to_owned(),
        set_own: "Set for this app only".to_owned(),
        follows: "Shared by every app. Click to set it for this app only".to_owned(),
        is_own: "Set for this app only. Click to share it again".to_owned(),
        reset_for_all: "Reset to default for every app".to_owned(),
        find_icon,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    /// The margin follows the shared value from now, or does not
    Follows(bool),
    Paper(usize),
    Copied,
    Reset,
}

/// A setting whose control is a dropdown, `follows` said of it where it is
/// shared
fn margin(follows: Option<bool>) -> SettingRow<'static, Sent> {
    let paper = Dropdown::new(numbered(["Plain", "Lined"]), &0, Sent::Paper);
    let row = SettingRow::new("Margin of the sheet", paper)
        .description("How wide the room beside the text of each sheet is.");
    match follows {
        Some(follows) => row.shared(follows, Sent::Follows, &shared_words()),
        None => row,
    }
}

/// A card with `rows`, `sheets/card/…`, as wide as its room
fn card(rows: Vec<(&'static str, SettingRow<'static, Sent>)>) -> View<'static, Sent> {
    alone(SettingsSection::new("sheets", "Sheets").rows(rows))
}

fn alone(section: SettingsSection<'static, Sent>) -> View<'static, Sent> {
    stages(Vec::<Part<'static, Sent>>::new(), Part::from(section))
}

fn boxes(view: &View<'static, Sent>, wide: f32) -> Vec<(String, Rectangle)> {
    view.shown(&renderer(), Size::new(wide, 2000.0)).boxes()
}

// A turn of the chain moves nothing, at any width: not a part of the row, and
// not the row under it. The parts are the same ones too, so none comes or goes.
#[test]
fn a_turn_of_the_chain_moves_nothing_at_any_width() {
    let at = |follows, wide| {
        let shared = margin(Some(follows)).preview(block(90.0, 40.0));
        let changed = margin(Some(follows)).changed(true, Sent::Reset, &reset_words());
        let rows = vec![
            ("margin", margin(Some(follows))),
            ("sample", shared),
            ("changed", changed),
            ("under", margin(None)),
        ];
        boxes(&card(rows), wide)
    };
    for wide in 200..=900_u16 {
        let wide = f32::from(wide);
        assert_eq!(at(true, wide), at(false, wide), "{wide}");
    }
}

/// What of a shared row's own parts stands where
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// The button, the control and the chain, beside the label
    BesideWithTheButton,
    /// The control and the chain, beside the label
    Beside,
    /// The control and the chain, under the label
    Under,
}

/// Rooms in which the row of [`margin`] stands in each way, the last of them
/// narrower than its label can be
const STAGES: [(f32, At); 4] = [
    (700.0, At::BesideWithTheButton),
    (420.0, At::Beside),
    (260.0, At::Under),
    (160.0, At::Under),
];

// The row's parts have one name each, directly under the row, in every stage
// that has them and in both states. The button is there only beside the label,
// where it is first; the parts are a separate group's gap apart, by what is seen of them. A row that has
// no chain has no part of that name, also where it keeps the room of one.
#[test]
fn the_three_parts_have_one_name_each_in_every_stage() {
    for follows in [true, false] {
        for (wide, at) in STAGES {
            let rows = vec![("margin", margin(Some(follows))), ("plain", margin(None))];
            let boxes = boxes(&card(rows), wide);
            let of = |row: &str| -> Vec<String> {
                let row = format!("sheets/card/{row}/");
                let mut names: Vec<_> = (boxes.iter())
                    .filter_map(|(path, _)| path.strip_prefix(&row))
                    .map(str::to_owned)
                    .collect();
                names.sort_unstable();
                names
            };
            let has_the_button = at == At::BesideWithTheButton;
            let button = has_the_button.then_some("use-shared");
            let names: Vec<_> = (["chain", "control", "label"].into_iter())
                .chain(button)
                .collect();
            assert_eq!(of("margin"), names, "{wide}");
            assert_eq!(of("plain"), ["control", "label"]);
            let part = |name: &str| named(&boxes, &format!("sheets/card/margin/{name}"));
            let (label, control) = (part("label"), part("control"));
            let chain = part("chain");
            let is_under = at == At::Under;
            assert_eq!(control.y > label.y + label.height, is_under, "{wide}");
            if is_under {
                assert_eq!(control.x + SPACE_XXS, label.x, "{wide}");
            }
            let order: Vec<_> = (button.map(part).into_iter())
                .chain([control, chain])
                .collect();
            // The button's words, the dropdown's and the chain's picture
            let of_the_button = button.map(|_| (SPACE_S, SPACE_S));
            let within: Vec<_> = (of_the_button.into_iter())
                .chain([
                    (SPACE_XXS, SPACE_XXXS),
                    (round_the_chain(), round_the_chain()),
                ])
                .collect();
            for (beside, within) in order.windows(2).zip(within.windows(2)) {
                let between = beside[1].x - beside[0].x - beside[0].width;
                assert_eq!(between + within[0].1 + within[1].0, APART);
                assert_eq!(beside[1].center_y(), beside[0].center_y());
            }
            assert_eq!(chain.size(), Size::new(26.0, 26.0));
        }
    }
}

/// How the shared row stands in a card `wide` wide
fn stands(row: &dyn Fn() -> SettingRow<'static, Sent>, wide: f32) -> At {
    let boxes = boxes(&card(vec![("margin", row())]), wide);
    let is_there = |name: &str| {
        let path = format!("sheets/card/margin/{name}");
        boxes.iter().any(|(at, _)| *at == path)
    };
    let part = |name: &str| named(&boxes, &format!("sheets/card/margin/{name}"));
    let (label, control) = (part("label"), part("control"));
    match (control.y > label.y + label.height, is_there("use-shared")) {
        (false, true) => At::BesideWithTheButton,
        (false, false) => At::Beside,
        (true, false) => At::Under,
        (true, true) => panic!("the button is under the label at {wide}"),
    }
}

// "Use shared" is the first thing to go as the room narrows: while the control
// and the chain fit beside the label they stay there without it, so its room
// sends nothing under the label. With a preview under the row it is the same.
#[test]
fn the_button_is_the_first_thing_to_go() {
    let plain = || margin(Some(false));
    let sampled = || plain().preview(block(180.0, 60.0));
    let rows: [(_, &dyn Fn() -> _); 2] = [("plain", &plain), ("a preview", &sampled)];
    for (what, row) in rows {
        let last = |stand: At| {
            let mut wides = (200..=900_u16).map(f32::from);
            wides.find(|wide| stands(row, *wide) == stand)
        };
        let (with, without) = (last(At::BesideWithTheButton), last(At::Beside));
        let (Some(with), Some(without)) = (with, without) else {
            panic!("{what}: {with:?} {without:?}");
        };
        println!("{what}: the button from {with}, the control beside from {without}");
        assert!(without < with, "{what}: {without} {with}");
        assert_eq!(stands(row, without - 1.0), At::Under, "{what}");
    }
}

// The strip that the control and the chain scroll in has the room of its bar
// under them where it scrolls, and is no higher where they fit. They have their
// names in it, directly under the row.
#[test]
fn a_strip_that_does_not_scroll_has_no_room_for_a_bar() {
    let under = |wide| {
        let words = shared_words();
        let row = SettingRow::new("Margin of the sheet", block(140.0, 32.0));
        let row = row.shared(false, Sent::Follows, &words);
        let boxes = boxes(&card(vec![("margin", row)]), wide);
        let part = |name: &str| named(&boxes, &format!("sheets/card/margin/{name}"));
        let (row, control) = (named(&boxes, "sheets/card/margin"), part("control"));
        assert_eq!(
            part("chain").x + round_the_chain() - control.x,
            140.0 + APART
        );
        assert!(control.y > part("label").y);
        row.y + row.height - control.y - control.height
    };
    let bar = crate::scroll::SCROLLBAR_WIDTH + crate::scroll::SCROLLBAR_GAP;
    // They need less than 190 beside the row's inset of 48
    assert_eq!((under(260.0), under(220.0)), (8.0, 8.0 + bar));
}

// The controls of a card stand in one line at the right, with a chain and
// without, whichever way the chain is turned. The filter hides the two shared
// rows here, and the others stand where they stood. A card with no shared
// setting keeps no room. A dropdown is in line by its caret, and its box ends
// past that.
#[test]
fn the_controls_of_a_card_stand_in_one_line_at_the_right() {
    let section = |has_shared: bool| {
        let shared = |follows| margin(has_shared.then_some(follows));
        SettingsSection::new("sheets", "Sheets").rows([
            ("follows", shared(true)),
            ("own", shared(false)),
            ("switch", SettingRow::new("Pine", block(52.0, 26.0))),
            ("wide", SettingRow::new("Pine cones", block(140.0, 32.0))),
        ])
    };
    let right = |section, names: &[&str]| -> Vec<f32> {
        let boxes = boxes(&alone(section), 700.0);
        let right = |name: &&str| {
            let box_of_it = named(&boxes, &format!("sheets/card/{name}/control"));
            let is_a_dropdown = ["follows", "own"].contains(name);
            box_of_it.x + box_of_it.width - if is_a_dropdown { SPACE_XXXS } else { 0.0 }
        };
        names.iter().map(right).collect()
    };
    let all = ["follows", "own", "switch", "wide"];
    let with_chains = 700.0 - SIDE - PICTURE - APART;
    assert_eq!(right(section(true), &all), [with_chains; 4]);
    let filter = Filter {
        words: SearchWords::typed("pine"),
        ..Filter::default()
    };
    let filtered = section(true).filtered(&filter);
    assert_eq!(
        (filtered.items.iter())
            .map(|item| item.is_hidden)
            .collect::<Vec<_>>(),
        [true, true, false, false]
    );
    assert_eq!(right(filtered, &["switch", "wide"]), [with_chains; 2]);
    assert_eq!(right(section(false), &all), [700.0 - SIDE; 4]);
}

const WINDOW: Size = Size::new(700.0, 400.0);

/// The one row in a window, with an item of the application's and a default,
/// and the box of a part of it
fn in_a_window(follows: bool) -> View<'static, Sent> {
    in_a_window_with(follows, &shared_words())
}

fn in_a_window_with(follows: bool, words: &SharedWords) -> View<'static, Sent> {
    let copy = MenuItem::new("Copy its name", Sent::Copied);
    let row = (margin(None).shared(follows, Sent::Follows, words))
        .menu(Menu::new().item(copy))
        .changed(true, Sent::Reset, &reset_words());
    card(vec![("margin", row)])
}

fn part(name: &str) -> Rectangle {
    let boxes = in_a_window(true).shown(&renderer(), WINDOW).boxes();
    named(&boxes, &format!("sheets/card/margin/{name}"))
}

// The chain, the button and the item of the menu send the one message, which
// says where to. While the setting follows, the button is unseen and sends
// nothing. The item is the last of the menu, after Reset, and says what
// choosing it does.
#[test]
fn each_of_the_three_places_sends_the_one_message() {
    for follows in [true, false] {
        let view = move || in_a_window(follows).into();
        let sent = Sent::Follows(!follows);
        let mut window = Mounted::new(WINDOW);
        window.frame(&view, Instant::now());
        let chain = window.press(&view, part("chain").center(), LEFT);
        assert_eq!(chain, std::slice::from_ref(&sent));
        let button = window.press(&view, part("use-shared").center(), LEFT);
        assert_eq!(button.is_empty(), follows);
        assert!(button.iter().all(|message| *message == sent));
        window.press(&view, part("label").center(), RIGHT);
        let row_of = |label| window.menu_row(label).map(|row| row.y);
        let (does, other) = match follows {
            true => ("Set for this app only", "Use shared"),
            false => ("Use shared", "Set for this app only"),
        };
        assert_eq!(row_of(other), None);
        let resets = match follows {
            true => "Reset to default for every app",
            false => "Reset to default",
        };
        let order = ["Copy its name", resets, does].map(row_of);
        assert!(order.iter().all(Option::is_some), "{order:?}");
        assert!(order.is_sorted(), "{order:?}");
        let item = window.menu_row(does).expect("it is there");
        assert_eq!(window.press(&view, item.center(), LEFT), [sent]);
    }
}

// A reset writes where the control does. While the setting follows that is for
// every application, and the item says so, whether the row was told of the
// default first or of the shared value. A setting that is not shared never says
// so.
#[test]
fn a_reset_says_whom_it_is_for() {
    let words = shared_words();
    let changed = |row: SettingRow<'static, Sent>| row.changed(true, Sent::Reset, &reset_words());
    let shared =
        |row: SettingRow<'static, Sent>, follows: bool| row.shared(follows, Sent::Follows, &words);
    let (all, own) = ("Reset to default for every app", "Reset to default");
    type Make<'a> = &'a dyn Fn() -> SettingRow<'static, Sent>;
    let rows: [(Make<'_>, &str, &str); 5] = [
        (&|| changed(shared(margin(None), true)), all, own),
        (&|| shared(changed(margin(None)), true), all, own),
        (&|| changed(shared(margin(None), false)), own, all),
        (&|| shared(changed(margin(None)), false), own, all),
        (&|| changed(margin(None)), own, all),
    ];
    for (at, (row, says, other)) in rows.into_iter().enumerate() {
        let view = || card(vec![("margin", row())]).into();
        let mut window = Mounted::new(WINDOW);
        window.frame(&view, Instant::now());
        window.press(&view, part("label").center(), RIGHT);
        assert_eq!(window.menu_row(other), None, "{at}");
        let item = window.menu_row(says).expect("it is there");
        assert_eq!(window.press(&view, item.center(), LEFT), [Sent::Reset]);
    }
}

/// The dark runs of the line across the middle of `at`: one where a whole chain
/// is drawn there and two where it is a broken one ([`shared_words`]).
fn runs(drawn: &[u8], at: Rectangle) -> usize {
    let first = at.center_y() as usize * WINDOW.width as usize;
    let line = first + at.x as usize..first + (at.x + at.width) as usize;
    let is_dark = |pixel: &[u8]| pixel[..3].iter().map(|part| u32::from(*part)).sum::<u32>() < 300;
    let dark: Vec<bool> = (drawn.chunks(4).take(line.end).skip(line.start))
        .map(is_dark)
        .collect();
    (dark.iter().zip(dark.iter().skip(1)))
        .filter(|(before, after)| !**before && **after)
        .count()
}

// While the setting is this application's own the chain is on, broken, and on
// the muted accent; while it follows it is off, whole, and on the card. In the
// menu the item has the icon of what it does, which is the other one.
#[test]
fn the_chain_is_broken_and_on_while_the_setting_is_its_own() {
    let (muted, _) = crate::muted_colours(&cosmic::Theme::light());
    let muted = [muted.r, muted.g, muted.b].map(|part| (part * 255.0).round() as u8);
    for follows in [true, false] {
        let view = move || in_a_window(follows).into();
        let mut window = Mounted::new(WINDOW);
        window.frame(&view, Instant::now());
        let drawn = window.drawn(&view);
        let chain = part("chain");
        // In the middle of its left side, clear of the icon
        let side = chain.center_y() as usize * WINDOW.width as usize + chain.x as usize + 2;
        let ground = drawn.chunks(4).nth(side).expect("it is in the window");
        assert_eq!(ground[..3] == muted, !follows, "{ground:?} {muted:?}");
        let (is_whole, does) = match follows {
            true => (1, "Set for this app only"),
            false => (2, "Use shared"),
        };
        assert_eq!(runs(&drawn, chain), is_whole, "{follows}");
        window.press(&view, part("label").center(), RIGHT);
        let item = window.menu_row(does).expect("it is there");
        let icon = Rectangle {
            width: 32.0,
            ..item
        };
        assert_eq!(runs(&window.drawn(&view), icon), 3 - is_whole, "{does}");
    }
}

// The chain says in its tip which way it is turned, and what a press does: the
// one of its two tips that is for the state it is in.
#[test]
fn the_chain_has_the_tip_of_its_state() {
    let chain = part("chain");
    let said = |follows: bool, words: SharedWords| {
        let view = move || in_a_window_with(follows, &words).into();
        Mounted::said_of(&view, WINDOW, chain)
    };
    let other = "Something else";
    for follows in [true, false] {
        let as_it_is = said(follows, shared_words());
        let with_follows = SharedWords {
            follows: other.to_owned(),
            ..shared_words()
        };
        let with_own = SharedWords {
            is_own: other.to_owned(),
            ..shared_words()
        };
        assert_eq!(said(follows, with_follows) != as_it_is, follows);
        assert_eq!(said(follows, with_own) != as_it_is, !follows);
        let view = move || in_a_window(follows).into();
        let mut window = Mounted::new(WINDOW);
        window.frame(&view, Instant::now());
        window.point(&view, chain.center());
        window.wait(&view);
        assert_eq!(window.informing(), Some(chain));
    }
}

// The room of a chain in a row that has none is empty: nothing is drawn in it,
// it says nothing, and a press there sends nothing and is not a press of
// another setting's chain.
#[test]
fn the_kept_room_is_empty() {
    let rows = || {
        card(vec![
            ("own", margin(Some(false))),
            ("plain", SettingRow::new("Pine", block(52.0, 26.0))),
        ])
    };
    let view = move || rows().into();
    let boxes = rows().shown(&renderer(), WINDOW).boxes();
    let chain = named(&boxes, "sheets/card/own/chain");
    let control = named(&boxes, "sheets/card/plain/control");
    let room = Rectangle {
        y: control.center_y() - chain.height / 2.0,
        ..chain
    };
    assert_eq!(
        room.x + round_the_chain(),
        control.x + control.width + APART
    );
    let mut window = Mounted::new(WINDOW);
    window.frame(&view, Instant::now());
    let drawn = window.drawn(&view);
    let pixel = |x: f32, y: f32| {
        let at = y as usize * WINDOW.width as usize + x as usize;
        drawn.chunks(4).nth(at).map(<[u8]>::to_vec)
    };
    // Beside it, between the control and the room
    let ground = pixel(room.x - 12.0, room.center_y());
    for across in 0..room.width as u16 {
        for down in 0..room.height as u16 {
            let (x, y) = (room.x + f32::from(across), room.y + f32::from(down));
            assert_eq!(pixel(x, y), ground, "{x} {y}");
        }
    }
    assert_eq!(window.press(&view, room.center(), LEFT), []);
    window.wait(&view);
    assert_eq!(window.informing(), None);
}

// Assistive technology is told of each shared row a button called by what it is
// while it is on, and whether it is on; and of the kept room of another row
// nothing.
#[cfg(feature = "a11y")]
#[test]
fn assistive_technology_is_told_what_the_chain_is() {
    use iced_accessibility::accesskit::{Role, Toggled};
    for follows in [true, false] {
        let rows = vec![("margin", margin(Some(follows))), ("plain", margin(None))];
        let section = SettingsSection::new("sheets", "Sheets").rows(rows);
        let told = crate::view::part_tests::told(&section.into(), WINDOW);
        let chains: Vec<_> = (told.iter())
            .filter(|node| node.label() == Some("Set for this app only"))
            .collect();
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].role(), Role::Button);
        assert_eq!(chains[0].toggled(), Some(Toggled::from(!follows)));
        // "Use shared" is told of while it is seen, and no other button is
        let buttons = told.iter().filter(|node| node.role() == Role::Button);
        assert_eq!(buttons.count(), if follows { 1 } else { 2 });
    }
}

// The list that the control has open stays open as the chain is turned, and
// the chain keeps the focus, so that the next Enter turns it back.
#[test]
fn an_open_list_and_the_focus_stay_across_a_turn() {
    let follows = || in_a_window(true).into();
    let own = || in_a_window(false).into();
    let mut window = Mounted::new(WINDOW);
    window.frame(&follows, Instant::now());
    window.press(&follows, part("control").center(), LEFT);
    let open = window.open_menu();
    assert!(open.is_some());
    for view in [&own as &dyn Fn() -> Element<'static, Sent>, &follows] {
        window.frame(view, Instant::now());
        assert_eq!(window.open_menu(), open);
        assert!(window.menu_row("Lined").is_some());
    }
    window.key(&follows, Named::Escape);
    let chain = part("chain");
    assert_eq!(window.focus_at(&follows, chain), Some(chain));
    let there = window.key(&follows, Named::Enter);
    assert_eq!(there, [Sent::Follows(false)]);
    assert_eq!(window.focused(&own), Some(chain));
    let back = window.key(&own, Named::Enter);
    assert_eq!(back, [Sent::Follows(true)]);
}

// "Use shared" pressed by a key goes out of sight with the focus on it. The
// keyboard's place is kept: Tab goes on to the control.
#[test]
fn the_keyboard_goes_on_from_the_button_that_was_pressed() {
    let own = || in_a_window(false).into();
    let follows = || in_a_window(true).into();
    let mut window = Mounted::new(WINDOW);
    window.frame(&own, Instant::now());
    let button = part("use-shared");
    assert_eq!(window.focus_at(&own, button), Some(button));
    assert_eq!(window.key(&own, Named::Enter), [Sent::Follows(true)]);
    assert_eq!(window.key(&follows, Named::Enter), []);
    assert_eq!(window.tab(&follows, false), Some(part("control")));
}

// "Show changed only" shows a setting that is this application's own, also at
// its default: somebody set it so here. One that follows is shown as any other
// setting is, by whether it is at its default.
#[test]
fn a_setting_of_this_applications_own_counts_as_changed() {
    let row = |follows, changed| margin(follows).changed(changed, Sent::Reset, &reset_words());
    let section = SettingsSection::new("sheets", "Sheets").rows([
        ("plain", row(None, false)),
        ("follows", row(Some(true), false)),
        ("follows-changed", row(Some(true), true)),
        ("own", row(Some(false), false)),
        ("own-changed", row(Some(false), true)),
    ]);
    let changed: Vec<Name> = section.changed().collect();
    let shown = ["follows-changed", "own", "own-changed"].map(Name::from);
    assert_eq!(changed, shown);
}
