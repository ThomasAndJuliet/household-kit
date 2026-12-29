// SPDX-License-Identifier: GPL-3.0-only

//! The row of a setting that follows a shared value, or does not
//! (`SettingRow::shared`): that a turn of its chain moves nothing, where its
//! parts stand in a card, and what each of them sends.

use super::filter::Filter;
use super::tests::reset_words;
use super::*;
use crate::test_renderer::renderer;
use crate::view::part_tests::{block, named};
use crate::view::{Dropdown, View, stages};
use crate::window::fixture::Mounted;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Rectangle, Size, mouse};
use std::time::Instant;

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
    let paper = Dropdown::new(["Plain", "Lined"], Some(0), Sent::Paper);
    let row = SettingRow::new("Margin of the sheet", paper)
        .description("How wide the room beside the text of each sheet is.");
    match follows {
        Some(follows) => row.shared(follows, Sent::Follows(!follows), &shared_words()),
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

/// The rooms in which the row of [`margin`] has its three stages, and in which
/// of them its parts are under its label
const STAGES: [(f32, bool); 3] = [(700.0, false), (420.0, true), (240.0, true)];

// The row's parts have one name each, directly under the row, in every stage
// and in both states. Beside the label the button is first, and under it last;
// the three are a separate group's gap apart. A row that has no chain has no
// part of that name, also where it keeps the room of one.
#[test]
fn the_three_parts_have_one_name_each_in_every_stage() {
    for follows in [true, false] {
        for (wide, is_under) in STAGES {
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
            assert_eq!(of("margin"), ["chain", "control", "label", "use-shared"]);
            assert_eq!(of("plain"), ["control", "label"]);
            let part = |name: &str| named(&boxes, &format!("sheets/card/margin/{name}"));
            let (label, control) = (part("label"), part("control"));
            let (chain, button) = (part("chain"), part("use-shared"));
            assert_eq!(control.y > label.y + label.height, is_under, "{wide}");
            let order = if is_under {
                assert_eq!(control.x, label.x, "{wide}");
                [control, chain, button]
            } else {
                [button, control, chain]
            };
            for beside in order.windows(2) {
                assert_eq!(beside[1].x - beside[0].x - beside[0].width, 24.0);
                assert_eq!(beside[1].center_y(), beside[0].center_y());
            }
            assert_eq!(chain.size(), Size::new(26.0, 26.0));
        }
    }
}

// The controls of a card stand in one line at the right, with a chain and
// without, whichever way the chain is turned. The filter hides the two shared
// rows here, and the others stand where they stood. A card with no shared
// setting keeps no room.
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
        let control = |name| named(&boxes, &format!("sheets/card/{name}/control"));
        let right = |control: Rectangle| control.x + control.width;
        names.iter().map(|name| right(control(name))).collect()
    };
    let all = ["follows", "own", "switch", "wide"];
    // The card's side, the row's inset, the chain and its gap
    let with_chains = 700.0 - 24.0 - 26.0 - 24.0;
    assert_eq!(right(section(true), &all), [with_chains; 4]);
    let filter = Filter {
        words: SearchWords::typed("pine"),
        changed_only: None,
    };
    let filtered = section(true).filtered(&filter);
    assert_eq!(
        (filtered.items.iter())
            .map(|item| item.is_hidden)
            .collect::<Vec<_>>(),
        [true, true, false, false]
    );
    assert_eq!(right(filtered, &["switch", "wide"]), [with_chains; 2]);
    assert_eq!(right(section(false), &all), [700.0 - 24.0; 4]);
}

const WINDOW: Size = Size::new(700.0, 400.0);

/// The one row in a window, with an item of the application's and a default,
/// and the box of a part of it
fn in_a_window(follows: bool) -> View<'static, Sent> {
    let copy = MenuItem::new("Copy its name", Sent::Copied);
    let row = margin(Some(follows)).menu(Menu::new().item(copy)).changed(
        true,
        Sent::Reset,
        &reset_words(),
    );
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
        let order = ["Copy its name", "Reset to default", does].map(row_of);
        assert!(order.iter().all(Option::is_some), "{order:?}");
        assert!(order.is_sorted(), "{order:?}");
        let item = window.menu_row(does).expect("it is there");
        assert_eq!(window.press(&view, item.center(), LEFT), [sent]);
    }
}

// The chain says in its tip which way it is turned, and what a press does.
#[test]
fn the_chain_has_a_tip_both_ways() {
    for follows in [true, false] {
        let view = move || in_a_window(follows).into();
        let mut window = Mounted::new(WINDOW);
        window.frame(&view, Instant::now());
        window.point(&view, part("chain").center());
        window.wait(&view);
        window.frame(&view, Instant::now());
        assert_eq!(window.informing(), Some(part("chain")));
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
