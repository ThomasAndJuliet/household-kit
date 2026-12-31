// SPDX-License-Identifier: GPL-3.0-only

//! Menus on the parts of a view (`IntoPart::menu`, `IntoPart::opens`), the
//! button that opens one ([`MenuButton`]) and the dropdown ([`Dropdown`]):
//! what a person does with them, under a window's owner
//! (`window::fixture::Mounted`), and what a menu may not change.

use super::choice::numbered;
use super::part_tests::{block, named};
use super::review_tests::Offsets;
use super::*;
use crate::button::ButtonLook;
use crate::menu::MenuItem;
use crate::settings::{SettingRow, SettingsSection};
use crate::test_renderer::renderer;
use crate::window::fixture::{Mounted, key_down};
use cosmic::iced::advanced::widget::{Id, operation};
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::{Point, Rectangle, Size, mouse, touch};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    /// A row of a menu, and what the menu is of
    Chose(&'static str, String),
    Paper(String, usize),
}

const PAPERS: [&str; 3] = ["Plain", "Lined", "Squared"];
const ROOM: Size = Size::new(600.0, 480.0);

/// How the list is shown
#[derive(Clone, Copy, Default)]
struct Shown {
    /// Its rows have no rows in their menus now
    empty: bool,
    /// All of it is in a dialog of the toolkit's
    dialog: bool,
    /// The list is a scroller this many lines high
    scrolls: Option<u16>,
}

/// The menu of the thing called `name`
fn menu_of(name: &str) -> Menu<Message> {
    let item = |label| MenuItem::new(label, Message::Chose(label, name.to_owned()));
    Menu::new().item(item("Copy")).item(item("Rename"))
}

/// A row of a list, called `name`, which has a menu: a title, a mark that has
/// a menu of its own with nothing in it now, a dropdown and a ⋮. In less room
/// than that needs, the title is over the others.
fn sheet(name: &'static str, shown: Shown) -> Part<'static, Message> {
    let title = || Label::new(name).one_line().named("title").grows();
    let mark = || block(24.0, 24.0).named("mark").menu(Menu::new());
    let paper = || {
        let on = move |at| Message::Paper(name.to_owned(), at);
        Dropdown::new(numbered(PAPERS), &1, on)
            .called("Paper")
            .named("paper")
    };
    let more = || MenuButton::more(format!("More about {name}")).named("more");
    let menu = if shown.empty {
        Menu::new()
    } else {
        menu_of(name)
    };
    let beside = row(
        Kind::ListRow,
        [
            title().fixed(),
            block(200.0, 10.0).into(),
            mark(),
            paper(),
            more(),
        ],
    );
    let under = column(
        Kind::ListRow,
        [title(), row(Kind::GroupRelated, [more(), mark(), paper()])],
    );
    let sheet = own_root([beside], under).menu(menu);
    // A row that comes and goes is an item, as a card's are
    sheet.named(name)
}

fn sheets(names: &[&'static str], shown: Shown) -> View<'static, Message> {
    let rows = names.iter().map(|name| sheet(name, shown));
    let list = column(Kind::GroupSeparate, rows);
    let list = match shown.scrolls {
        Some(lines) => scroller(list).up_to(Extent::lines(lines)).named("list"),
        None => list.named("list"),
    };
    stages(
        [] as [Part<'_, Message>; 0],
        column(Kind::GroupSeparate, [list]),
    )
}

/// The list as a window shows it
fn shown(names: &[&'static str], how: Shown) -> Element<'static, Message> {
    let list: Element<'static, Message> = sheets(names, how).into();
    if !how.dialog {
        return list;
    }
    use cosmic::iced::widget as native;
    let page = native::space().width(ROOM.width).height(ROOM.height);
    cosmic::widget::popover(page)
        .modal(true)
        .position(cosmic::widget::popover::Position::Point(Point::ORIGIN))
        .popup(list)
        .into()
}

/// The box of the part at `path` in the list
fn at(names: &[&'static str], room: Size, path: &str) -> Rectangle {
    let boxes = sheets(names, Shown::default())
        .shown(&renderer(), room)
        .boxes();
    named(&boxes, &format!("list/{path}"))
}

/// A window in which the list has had its first frame
fn window(view: &dyn Fn() -> Element<'static, Message>, room: Size) -> Mounted {
    let mut window = Mounted::new(room);
    window.frame(view, Instant::now());
    window
}

/// Whether the open menu is what the part at `path` declares with `word`
fn is_open(window: &Mounted, path: &str, word: &str) -> bool {
    window
        .open_menu()
        .is_some_and(|source| format!("{source:?}").contains(&format!("/{path}:{word}\"")))
}

const LEFT: mouse::Button = mouse::Button::Left;
const RIGHT: mouse::Button = mouse::Button::Right;

/// Whether `card` hangs from the control `under`: its top on the control's
/// bottom edge, and their left edges on one line, or their right edges where
/// there is no room for that. A card is never nearer to the window's edge than 8,
/// where a control may be
fn starts_at(card: Rectangle, under: Rectangle) -> bool {
    let on_one = |a: f32, b: f32| (a - b).abs() <= 0.5;
    on_one(card.y, under.y + under.height)
        && (on_one(card.x, under.x.max(8.0)) || on_one(card.x + card.width, under.x + under.width))
}

// A right press anywhere on a part opens the menu of the nearest thing that
// has one: on the row's words the row's; on a dropdown in it, which answers
// its own press alone, the row's; and on a part whose menu is empty now, what
// is round it. It is so in a window's view and in a dialog of the toolkit's
// over it.
#[test]
fn a_right_press_opens_the_menu_of_the_thing_it_is_on() {
    for dialog in [false, true] {
        let how = Shown {
            dialog,
            ..Shown::default()
        };
        let view = || shown(&["Kelp", "Dunes"], how);
        let mut window = window(&view, ROOM);
        for path in ["title", "paper", "mark", "more"] {
            let on = at(&["Kelp", "Dunes"], ROOM, &format!("Dunes/{path}"));
            window.press(&view, on.center(), RIGHT);
            assert!(is_open(&window, "list/Dunes", "menu"), "{dialog}: {path}");
            let card = window.menu_card().expect("the menu is shown");
            assert!((card.y - on.center_y()).abs() <= 8.0, "at the pointer");
            window.key(&view, Named::Escape);
            assert_eq!(window.open_menu(), None);
        }
        window.press(&view, at(&["Kelp"], ROOM, "Kelp/title").center(), RIGHT);
        let copy = window.menu_row("Copy").expect("the row is shown");
        assert_eq!(
            window.press(&view, copy.center(), LEFT),
            [Message::Chose("Copy", "Kelp".into())]
        );
        assert_eq!(window.open_menu(), None);
        assert_eq!(window.menu_mistakes(), []);
    }
}

// The ⋮ says of no menu: in a row that has one it opens the row's, under
// itself. Its second press closes it, and it has the focus then, though it
// was pressed and not reached by a key. By key the same.
#[test]
fn a_more_button_opens_the_menu_of_the_row_it_is_in() {
    for dialog in [false, true] {
        let how = Shown {
            dialog,
            ..Shown::default()
        };
        let view = || shown(&["Kelp", "Dunes"], how);
        let mut window = window(&view, ROOM);
        let more = at(&["Kelp", "Dunes"], ROOM, "Kelp/more");
        assert_eq!(more.size(), Size::new(32.0, 32.0));
        window.press(&view, more.center(), LEFT);
        assert!(is_open(&window, "list/Kelp", "menu"), "{dialog}");
        let card = window.menu_card().expect("the menu is shown");
        assert!(starts_at(card, more), "{card:?} under {more:?}");
        window.press(&view, more.center(), LEFT);
        assert_eq!(window.open_menu(), None, "its second press closes it");
        assert_eq!(window.focused(&view), None, "a press drops the focus");
        // By key, once a key that closed the menu has given it the focus
        window.press(&view, more.center(), LEFT);
        window.key(&view, Named::Escape);
        assert_eq!(window.focused(&view), Some(more), "{dialog}");
        window.key(&view, Named::Enter);
        assert!(is_open(&window, "list/Kelp", "menu"));
        let mut sent = window.key(&view, Named::ArrowDown);
        sent.extend(window.key(&view, Named::Enter));
        assert_eq!(sent, [Message::Chose("Rename", "Kelp".into())]);
        assert_eq!(window.open_menu(), None);
        assert_eq!(window.focused(&view), Some(more), "{dialog}");
    }
}

// One press goes from one open menu to another: from a row's to that of the
// row above it, by its ⋮; to a dropdown's list; and to a menu at the pointer.
// The control that asked last has the focus at the end.
#[test]
fn a_press_on_another_control_opens_its_menu_in_place_of_the_open_one() {
    let names = ["Kelp", "Dunes"];
    let view = || shown(&names, Shown::default());
    let mut window = window(&view, ROOM);
    window.press(&view, at(&names, ROOM, "Dunes/more").center(), LEFT);
    assert!(is_open(&window, "list/Dunes", "menu"));
    let more = at(&names, ROOM, "Kelp/more");
    window.press(&view, more.center(), LEFT);
    assert!(is_open(&window, "list/Kelp", "menu"));
    window.key(&view, Named::Escape);
    assert_eq!(window.focused(&view), Some(more));
    window.press(&view, more.center(), LEFT);
    let paper = at(&names, ROOM, "Kelp/paper");
    window.press(&view, paper.center(), LEFT);
    assert!(is_open(&window, "list/Kelp/paper", "opens"));
    window.press(&view, at(&names, ROOM, "Kelp/title").center(), RIGHT);
    assert!(is_open(&window, "list/Kelp", "menu"));
}

// A dropdown opens its list under itself, no narrower than itself, and sends
// what is chosen. A press drops the focus, as it does on every button, and a
// key that chooses leaves it on the dropdown. In a view it is given no name but
// its part's.
#[test]
fn a_dropdown_in_a_view_is_chosen_from() {
    for dialog in [false, true] {
        let how = Shown {
            dialog,
            ..Shown::default()
        };
        let view = || shown(&["Kelp", "Dunes"], how);
        let mut window = window(&view, ROOM);
        let paper = at(&["Kelp", "Dunes"], ROOM, "Kelp/paper");
        window.press(&view, paper.center(), LEFT);
        assert!(is_open(&window, "list/Kelp/paper", "opens"), "{dialog}");
        let card = window.menu_card().expect("the list is shown");
        assert!(starts_at(card, paper), "{card:?} under {paper:?}");
        assert!(card.width >= paper.width);
        let lined = window.menu_row("Squared").expect("the option is shown");
        assert_eq!(
            window.press(&view, lined.center(), LEFT),
            [Message::Paper("Kelp".into(), 2)]
        );
        assert_eq!(window.open_menu(), None);
        assert_eq!(window.focused(&view), None, "{dialog}");
        window.press(&view, paper.center(), LEFT);
        window.key(&view, Named::ArrowDown);
        window.key(&view, Named::Enter);
        assert_eq!(window.open_menu(), None);
        assert_eq!(window.focused(&view), Some(paper), "{dialog}");
    }
}

// A row whose menu has nothing in it now has none: neither press opens
// anything, and it is no mistake of the view's. The dropdown in it still
// opens.
#[test]
fn an_empty_menu_opens_nothing() {
    let how = Shown {
        empty: true,
        ..Shown::default()
    };
    let view = || shown(&["Kelp"], how);
    let mut window = window(&view, ROOM);
    window.press(&view, at(&["Kelp"], ROOM, "Kelp/title").center(), RIGHT);
    assert_eq!(window.open_menu(), None);
    window.press(&view, at(&["Kelp"], ROOM, "Kelp/more").center(), LEFT);
    assert_eq!(window.open_menu(), None);
    assert_eq!(sheets(&["Kelp"], how).problems(&renderer(), ROOM), []);
    window.press(&view, at(&["Kelp"], ROOM, "Kelp/paper").center(), LEFT);
    assert!(window.open_menu().is_some());
}

// The window is made narrower while a menu is open, and the row takes its
// other arrangement, in which the ⋮ and the dropdown are other widgets at
// other places. Their name paths are the same, so in the first view of the
// new width the menu is open still, under its own control, and closing it
// gives that control the focus.
#[test]
fn an_open_menu_stays_when_its_row_takes_another_arrangement() {
    let names = ["Kelp"];
    let narrow = Size::new(300.0, 480.0);
    let view = || shown(&names, Shown::default());
    for (path, source, word) in [
        ("Kelp/more", "list/Kelp", "menu"),
        ("Kelp/paper", "list/Kelp/paper", "opens"),
    ] {
        for rooms in [[ROOM, narrow], [narrow, ROOM]] {
            let [before, after] = rooms.map(|room| at(&names, room, path));
            assert_ne!(before.position(), after.position(), "{path}");
            let mut window = window(&view, rooms[0]);
            window.press(&view, before.center(), LEFT);
            assert!(is_open(&window, source, word), "{path}");
            window.resize(rooms[1]);
            window.frame(&view, Instant::now());
            assert!(is_open(&window, source, word), "{path}");
            let card = window.menu_card().expect("the menu is shown");
            assert!(starts_at(card, after), "{path}: {card:?} under {after:?}");
            window.key(&view, Named::Escape);
            assert_eq!(window.open_menu(), None);
            assert_eq!(window.focused(&view), Some(after), "{path}");
        }
    }
}

// The same of a setting's control, whose last arrangement scrolls it
// sideways: it has one name path in all of them.
#[test]
fn a_dropdown_of_a_setting_stays_open_in_each_arrangement_of_its_row() {
    let page = || {
        let on = |at| Message::Paper(String::new(), at);
        let papers = ["Plain", "Lined, with a margin at each side"];
        let paper = Dropdown::new(numbered(papers), &0, on);
        let section: Part<'static, Message> = SettingsSection::new("sheets", "Sheets")
            .rows([("paper", SettingRow::new("Paper", paper))])
            .into();
        stages([] as [Part<'_, Message>; 0], section)
    };
    let view = || -> Element<'static, Message> { page().into() };
    let renderer = renderer();
    let wide = Size::new(500.0, 400.0);
    let control = |room| {
        let boxes = page().shown(&renderer, room).boxes();
        named(&boxes, "sheets/card/paper/control")
    };
    let mut window = window(&view, wide);
    window.press(&view, control(wide).center(), LEFT);
    assert!(is_open(&window, "sheets/card/paper/control", "opens"));
    let mut stages_shown = Vec::new();
    for width in [400.0, 330.0, 240.0] {
        let room = Size::new(width, 400.0);
        assert_eq!(page().problems(&renderer, room), [], "{width}");
        window.resize(room);
        window.frame(&view, Instant::now());
        assert!(
            is_open(&window, "sheets/card/paper/control", "opens"),
            "{width}"
        );
        let parts = page().shown(&renderer, room).parts();
        let row = parts.iter().find(|part| part.path == "sheets/card/paper");
        stages_shown.push(row.and_then(|row| row.stage));
    }
    stages_shown.dedup();
    assert!(stages_shown.len() > 1, "{stages_shown:?}");
    assert_eq!(stages_shown.last(), Some(&Some(2)), "the strip is reached");
}

// A row arrives above the one whose menu is open. In the first view with it
// the menu is where its own row is, and a press there acts on that row. When
// the row itself leaves, its menu closes, and does not act on the row that is
// then in its place.
#[test]
fn an_open_menu_keeps_to_its_row_as_rows_arrive_and_leave() {
    let one = || shown(&["Kelp"], Shown::default());
    let two = || shown(&["Dunes", "Kelp"], Shown::default());
    let other = || shown(&["Dunes"], Shown::default());
    let mut window = window(&one, ROOM);
    window.press(&one, at(&["Kelp"], ROOM, "Kelp/more").center(), LEFT);
    window.frame(&two, Instant::now());
    let more = at(&["Dunes", "Kelp"], ROOM, "Kelp/more");
    let card = window.menu_card().expect("the menu is shown");
    assert!(starts_at(card, more), "{card:?} under {more:?}");
    let copy = window.menu_row("Copy").expect("the row is shown");
    assert_eq!(
        window.press(&two, copy.center(), LEFT),
        [Message::Chose("Copy", "Kelp".into())]
    );
    assert_eq!(window.focused(&two), None, "the pointer did it all");
    window.press(&two, more.center(), LEFT);
    let copy = window.menu_row("Copy").expect("the row is shown");
    let sent = window.press(&other, copy.center(), LEFT);
    assert_eq!(sent, []);
    assert_eq!(window.open_menu(), None);
}

// A menu whose ⋮ is in a list that has been scrolled stands under the ⋮ as it
// is seen, and so does a menu in a view shown in a scroller for want of room.
#[test]
fn a_menu_stands_at_its_control_in_a_scrolled_list() {
    let names = ["Kelp", "Dunes", "Reeds", "Marram", "Samphire", "Thrift"];
    let how = Shown {
        scrolls: Some(8),
        ..Shown::default()
    };
    let view = || shown(&names, how);
    let unscrolled = {
        let boxes = sheets(&names, how).shown(&renderer(), ROOM).boxes();
        named(&boxes, "list/Reeds/more")
    };
    let by = 60.0;
    let mut window = window(&view, ROOM);
    window.operate(
        &view,
        &mut Offsets {
            to: vec![by],
            found: Vec::new(),
        },
    );
    window.frame(&view, Instant::now());
    let seen = Rectangle {
        y: unscrolled.y - by,
        ..unscrolled
    };
    window.press(&view, seen.center(), LEFT);
    assert!(is_open(&window, "list/Reeds", "menu"));
    let card = window.menu_card().expect("the menu is shown");
    assert!(starts_at(card, seen), "{card:?} under {seen:?}");
    window.press(&view, seen.center(), LEFT);
    assert_eq!(window.open_menu(), None);
    // By the right press too
    window.press(&view, seen.center(), RIGHT);
    let card = window.menu_card().expect("the menu is shown");
    assert!((card.y - seen.center_y()).abs() <= 8.0, "{card:?}");
}

/// A menu stays at the control that asked for it while that is there, also
/// where another part answers the control by now: it does not go to another
/// control of its part, nor does the focus.
#[test]
fn a_menu_stays_at_its_control_when_another_menu_is_the_controls_by_now() {
    let sheet = |filled: bool| {
        let own = if filled {
            menu_of("Dunes")
        } else {
            Menu::new()
        };
        let sort = MenuButton::more("Sort").opens(own).named("sort");
        let more = MenuButton::more("More").named("more");
        let parts = [sort, block(200.0, 10.0).into(), more];
        let sheet = row(Kind::ListRow, parts)
            .named("sheet")
            .menu(menu_of("Kelp"));
        stages([] as [Part<'_, Message>; 0], sheet)
    };
    let boxes = sheet(true).shown(&renderer(), ROOM).boxes();
    let (sort, more) = (named(&boxes, "sheet/sort"), named(&boxes, "sheet/more"));
    let (empty, filled) = (|| sheet(false).into(), || sheet(true).into());
    let mut window = window(&empty, ROOM);
    window.press(&empty, sort.center(), LEFT);
    assert!(is_open(&window, "sheet", "menu"));
    let card = window.menu_card().expect("the menu is shown");
    assert!(starts_at(card, sort), "{card:?} under {sort:?}");
    for _ in 0..2 {
        window.frame(&filled, Instant::now());
        assert!(is_open(&window, "sheet", "menu"));
        assert_eq!(window.menu_card(), Some(card));
    }
    window.key(&filled, Named::Escape);
    assert_eq!(window.open_menu(), None);
    assert_ne!(window.focused(&filled), Some(more));
}

/// What the check says of a view that is `part` alone, in words
fn said(part: Part<'static, Message>) -> Vec<String> {
    let view = stages([] as [Part<'_, Message>; 0], part);
    let found = view.problems(&renderer(), ROOM);
    found.iter().map(ToString::to_string).collect()
}

/// A dropdown opens its list, whatever else it is told that it opens; that it
/// was told is reported. So is a button that is told twice.
#[test]
fn a_control_told_what_it_opens_twice_keeps_the_first_and_is_reported() {
    let paper = || {
        let on = |at| Message::Paper("Kelp".to_owned(), at);
        Dropdown::new(numbered(PAPERS), &0, on)
            .called("Paper")
            .opens(menu_of("Kelp"))
    };
    let sheet = || row(Kind::ListRow, [paper().named("paper")]).named("sheet");
    let already = " was told what it opens, and has that already: it keeps what it had";
    let reported = "stage 0: `sheet/paper` in `sheet`".to_owned() + already;
    assert_eq!(said(sheet()), [reported]);
    let view = || Element::from(stages([] as [Part<'_, Message>; 0], sheet()));
    let boxes = stages([] as [Part<'_, Message>; 0], sheet());
    let boxes = boxes.shown(&renderer(), ROOM).boxes();
    let mut window = window(&view, ROOM);
    window.press(&view, named(&boxes, "sheet/paper").center(), LEFT);
    let lined = window.menu_row("Lined").expect("its list is what it opens");
    let sent = window.press(&view, lined.center(), LEFT);
    assert_eq!(sent, [Message::Paper("Kelp".into(), 1)]);
    let sort = MenuButton::more("Sort").opens(menu_of("Kelp"));
    let sort = sort.opens(menu_of("Dunes")).named("sort");
    assert_eq!(said(row(Kind::ListRow, [sort]).named("sheet")).len(), 1);
    // A menu of its own beside its list is another word, and no mistake
    let on = |at| Message::Paper("Kelp".to_owned(), at);
    let both = Dropdown::new(numbered(PAPERS), &0, on)
        .called("Paper")
        .menu(menu_of("Kelp"));
    let both = row(Kind::ListRow, [both.named("paper")]).named("sheet");
    assert_eq!(said(both), Vec::<String>::new());
}

/// What a named strip or own root shows is known by its name, where it has none
/// of its own. A menu on both, said with one word, is one identity for two
/// menus, and is reported.
#[test]
fn a_menu_on_a_part_and_on_what_holds_it_under_one_name_is_reported() {
    let inner = || row(Kind::ListRow, [block(30.0, 30.0).named("mark")]);
    let menu = || menu_of("Kelp");
    let both = " has a menu, and so has what holds it, by whose name both are known: a part \
                with no name of its own is known by its holder's";
    let reported = "stage 0: a part with no name in `sheet/list`".to_owned() + both;
    let held = |part: Part<'static, Message>| said(row(Kind::ListRow, [part]).named("sheet"));
    let strip = sideways(inner().menu(menu())).named("list").menu(menu());
    assert_eq!(held(strip), [reported.as_str()]);
    let root = own_root([] as [Part<'_, Message>; 0], inner().menu(menu()))
        .named("list")
        .menu(menu());
    assert_eq!(held(root), [reported.as_str()]);
    let more = MenuButton::more("More").opens(menu());
    let strip = sideways(more).named("list").opens(menu());
    assert_eq!(held(strip), [reported.as_str()]);
    // With a name of its own, or with the other word, they are two
    let none = Vec::<String>::new();
    let strip = sideways(inner().menu(menu()).named("inner")).named("list");
    assert_eq!(held(strip.menu(menu())), none);
    let more = MenuButton::more("More").opens(menu());
    assert_eq!(held(sideways(more).named("list").menu(menu())), none);
}

// Two more mistakes a view can make with a menu, each said with the part's
// name or that of what holds it.
#[test]
fn a_menu_with_no_name_and_a_button_with_no_menu_are_reported() {
    let more = || MenuButton::more("More");
    let held = |part: Part<'static, Message>| row(Kind::ListRow, [part]).named("sheet");
    let no_name = " has a menu, which never opens: a menu is known by the name of its part";
    let nothing = " opens a menu, and neither it nor anything round it has one";
    // No name: of a part with a menu, of a control that opens one, and of a
    // dropdown. The ⋮ in the part is not said to open nothing.
    let unnamed = "stage 0: a part with no name in `sheet`".to_owned() + no_name;
    let unnamed = unnamed.as_str();
    let inner = row(Kind::ListRow, [more().into()]).menu(menu_of("Kelp"));
    assert_eq!(said(held(inner)), [unnamed]);
    assert_eq!(said(held(more().opens(menu_of("Kelp")))), [unnamed]);
    let paper = Dropdown::new(numbered(PAPERS), None::<&usize>, |at| {
        Message::Paper(String::new(), at)
    });
    assert_eq!(said(held(paper.called("Paper"))), [unnamed]);
    let root = row(Kind::ListRow, [more().into()]).menu(menu_of("Kelp"));
    assert_eq!(said(root), ["stage 0: the stage".to_owned() + no_name]);
    // Nothing that answers
    assert_eq!(
        said(held(more().named("more"))),
        ["stage 0: `sheet/more` in `sheet`".to_owned() + nothing]
    );
    assert_eq!(
        said(held(more().into())),
        ["stage 0: a part with no name in `sheet`".to_owned() + nothing]
    );
    // A menu on its neighbour is not round it
    let beside = [
        block(30.0, 30.0).menu(menu_of("Kelp")).named("mark"),
        more().named("more"),
    ];
    assert_eq!(said(row(Kind::ListRow, beside).named("sheet")).len(), 1);
    // What a named strip shows is known by the strip's name, and what a frame
    // or a row holds is not
    let paper = || {
        let on = |at| Message::Paper(String::new(), at);
        Dropdown::new(numbered(PAPERS), None::<&usize>, on).called("Paper")
    };
    let strip = sideways(paper()).named("paper");
    assert_eq!(said(held(strip)), Vec::<String>::new());
    let framed = frame(Kind::Card, paper()).named("paper");
    assert_eq!(said(held(framed)).len(), 1);
    // What answers, now or later
    let none = Vec::<String>::new();
    assert_eq!(said(held(more().into()).menu(Menu::new())), none);
    assert_eq!(said(held(more().named("more").opens(Menu::new()))), none);
    // A disabled dropdown asks for nothing
    let paper = Dropdown::new(numbered(PAPERS), None::<&usize>, |at| {
        Message::Paper(String::new(), at)
    });
    assert_eq!(
        said(held(
            paper
                .disabled("No paper is left")
                .called("Paper")
                .named("paper")
        )),
        none
    );
}

// A menu that comes and goes keeps what is inside the part: the scroller has
// no name, so its reading position is kept by its place among the widgets
// alone.
#[test]
fn what_is_inside_a_part_keeps_its_state_as_its_menu_comes_and_goes() {
    let reader = |menu: Menu<Message>| -> Element<'static, Message> {
        let text = scroller(block(100.0, 3000.0)).up_to(Extent::lines(5));
        let page = column(Kind::GroupSeparate, [text.into()]).named("page");
        let page = page.opens(menu.clone()).menu(menu);
        stages([] as [Part<'_, Message>; 0], page).into()
    };
    let some = || reader(menu_of("page"));
    let nothing = || reader(Menu::new());
    let builds: [&dyn Fn() -> Element<'static, Message>; 5] =
        [&nothing, &some, &nothing, &some, &some];
    let mut window = Mounted::new(ROOM);
    for (pass, view) in builds.into_iter().enumerate() {
        let mut read = Offsets {
            to: if pass == 0 { vec![700.0] } else { Vec::new() },
            found: Vec::new(),
        };
        window.operate(view, &mut read);
        assert_eq!(read.found, [if pass == 0 { 0.0 } else { 700.0 }]);
    }
}

// Two views in one window are two views though they say the same names: the
// menu of a row in one is not that of the same row in the other.
#[test]
fn the_same_view_twice_in_a_window_has_two_menus() {
    let half = || {
        let half = shown(&["Kelp"], Shown::default());
        cosmic::iced::widget::container(half).height(200).into()
    };
    let view = || -> Element<'static, Message> {
        cosmic::iced::widget::column(vec![half(), half()]).into()
    };
    let mut window = window(&view, ROOM);
    let more = at(&["Kelp"], ROOM, "Kelp/more");
    window.press(&view, more.center(), LEFT);
    let first = window.open_menu();
    assert!(first.is_some());
    window.press(&view, more.center(), LEFT);
    let second = Point::new(more.center_x(), more.center_y() + 200.0);
    window.press(&view, second, LEFT);
    assert!(window.open_menu().is_some());
    assert_ne!(window.open_menu(), first);
    assert_eq!(window.menu_mistakes(), []);
}

// The components are leaves whose size is a function of their value: the ⋮
// a control's square, the button with a word as wide as its word and its ▾
// need, and the dropdown as wide as its widest choice needs whichever is
// chosen. The dropdown fills the box a view gives it.
#[test]
fn the_controls_that_open_a_menu_are_leaves() {
    let renderer = renderer();
    for button in [
        MenuButton::more("More"),
        MenuButton::new(ButtonLook::Tertiary, "Sort"),
        MenuButton::new(ButtonLook::Secondary, "Sort"),
    ] {
        assert_eq!(check::<Message, _>(&button, &renderer), [], "{button:?}");
    }
    let paper = |chosen: Option<usize>| {
        let on = |at| Message::Paper(String::new(), at);
        Dropdown::new(numbered(PAPERS), chosen.as_ref(), on)
    };
    let width = |part: Part<'static, Message>| {
        let view = stages(
            [] as [Part<'_, Message>; 0],
            row(Kind::GroupRelated, [part.named("paper")]),
        );
        named(&view.shown(&renderer, ROOM).boxes(), "paper").width
    };
    let own = paper(None).preferred_width();
    for chosen in [None, Some(0), Some(2)] {
        assert_eq!(width(paper(chosen).into()), own, "{chosen:?}");
        assert_eq!(
            width(paper(chosen).disabled("No paper is left").into()),
            own
        );
    }
    assert!(width(paper(None).grows()) > own + 100.0);
}

// The Menu key opens the menu of the thing the focused control is in, at the
// control.
#[test]
fn the_menu_key_opens_the_rows_menu_at_the_focused_control() {
    let view = || shown(&["Kelp"], Shown::default());
    let mut window = window(&view, ROOM);
    let paper = at(&["Kelp"], ROOM, "Kelp/paper");
    window.press(&view, paper.center(), LEFT);
    window.key(&view, Named::Escape);
    assert_eq!(window.focused(&view), Some(paper));
    window.key(&view, Named::ContextMenu);
    assert!(is_open(&window, "list/Kelp", "menu"));
    let card = window.menu_card().expect("the menu is shown");
    assert!(starts_at(card, paper), "{card:?} under {paper:?}");
    window.key(&view, Named::Escape);
    assert_eq!(window.focused(&view), Some(paper));
}

/// A box to write in, whose identity is this name.
#[derive(Clone, Value)]
struct Writes(&'static str);

impl<'a> Leaf<'a, Message> for Writes {
    fn view(&self, _: Level) -> Element<'a, Message> {
        cosmic::iced::widget::text_input("", "abc")
            .id(Id::new(self.0))
            .on_input(|words| Message::Chose("Typed", words))
            .width(120)
            .into()
    }
}

// An application answers a menu's row by showing a box to write in and giving it
// the focus; or it gives a box the focus while a menu is open, which closes
// later. The box has the focus after: not what opened the menu, where a key
// closed it, and not what had the focus before, where a press did. Tab and F6 go
// on from it.
#[test]
fn a_menu_that_closes_leaves_the_focus_where_the_application_put_it() {
    let page = || {
        let boxes = [
            Writes("composer").named("composer"),
            Writes("name").named("name"),
        ];
        let sheet = sheet("Kelp", Shown::default());
        stages(
            [] as [Part<'_, Message>; 0],
            column(Kind::GroupSeparate, boxes.into_iter().chain([sheet])),
        )
    };
    let view = || -> Element<'static, Message> { page().into() };
    let boxes = page().shown(&renderer(), ROOM).boxes();
    let [composer, name, title] =
        ["composer", "name", "Kelp/title"].map(|path| named(&boxes, path));
    let give = |window: &mut Mounted| {
        let mut focus = operation::focusable::focus::<()>(Id::new("name"));
        window.operate(&view, &mut focus);
    };
    for by_key in [false, true] {
        let opened = || {
            let mut window = window(&view, ROOM);
            window.press(&view, composer.center(), LEFT);
            assert_eq!(window.focused(&view), Some(composer));
            window.press(&view, title.center(), RIGHT);
            assert!(window.open_menu().is_some());
            window
        };
        // The answer to a row. The runtime gives the focus on the first view
        // after the row was chosen, before that view hears of anything.
        let mut window = opened();
        let sent = if by_key {
            window.key(&view, Named::ArrowDown);
            window.send(&view, &[key_down(Named::Enter)])
        } else {
            let copy = window.menu_row("Copy").expect("the row is shown");
            window.point(&view, copy.center());
            window.click(&view)
        };
        assert_eq!(sent, [Message::Chose("Copy", "Kelp".into())]);
        assert_eq!(window.open_menu(), None);
        give(&mut window);
        assert_eq!(window.focused(&view), Some(name), "a row, {by_key}");
        // While the menu is open
        let mut window = opened();
        give(&mut window);
        if by_key {
            window.key(&view, Named::Escape);
        } else {
            let beside = Point::new(ROOM.width - 2.0, ROOM.height - 2.0);
            window.press(&view, beside, LEFT);
        }
        assert_eq!(window.open_menu(), None);
        assert_eq!(window.focused(&view), Some(name), "while open, {by_key}");
    }
    // A key that leaves the menu goes on from the box, as it does where no menu
    // was opened
    for key in [Named::Tab, Named::F6] {
        let [with_a_menu, without] = [true, false].map(|has_a_menu| {
            let mut window = window(&view, ROOM);
            window.press(&view, composer.center(), LEFT);
            if has_a_menu {
                window.press(&view, title.center(), RIGHT);
                assert!(window.open_menu().is_some());
            }
            give(&mut window);
            window.key(&view, key);
            assert_eq!(window.open_menu(), None);
            window.focused(&view)
        });
        assert_eq!(with_a_menu, without, "{key:?}");
    }
}

/// A page that scrolls, longer than its room: a dropdown, and a switch under it.
fn long_page() -> View<'static, Message> {
    let paper = Dropdown::new(numbered(PAPERS), &0, |at| Message::Paper(String::new(), at));
    let switch = Switch::new(false, |on| Message::Chose("Switch", on.to_string()));
    let parts = [
        paper.called("Paper").named("paper"),
        block(100.0, 200.0).into(),
        switch.called("Ring").named("ring").fixed(),
        block(100.0, 3000.0).into(),
    ];
    stages(
        [] as [Part<'_, Message>; 0],
        scroller(column(Kind::GroupSeparate, parts)).into_part(),
    )
}

/// A window with [`long_page`], whose dropdown a finger has opened, the boxes of
/// the dropdown and the switch.
fn opened_by_a_finger() -> (Mounted, [Rectangle; 2]) {
    let view = || -> Element<'static, Message> { long_page().into() };
    let boxes = long_page().shown(&renderer(), ROOM).boxes();
    let [paper, ring] = ["paper", "ring"].map(|path| named(&boxes, path));
    let mut window = window(&view, ROOM);
    let (id, position) = (touch::Finger(1), paper.center());
    window.finger(&view, touch::Event::FingerPressed { id, position });
    window.finger(&view, touch::Event::FingerLifted { id, position });
    window.frame(&view, Instant::now());
    assert!(window.open_menu().is_some(), "a tap opens the list");
    (window, [paper, ring])
}

// A tap outside an open list closes it and does no more, as a press of the mouse
// there does: the switch under the finger stays as it is. The next tap turns it.
#[test]
fn a_tap_outside_a_menu_closes_it_and_works_nothing() {
    let view = || -> Element<'static, Message> { long_page().into() };
    let (mut window, [paper, ring]) = opened_by_a_finger();
    let id = touch::Finger(2);
    let tap = |window: &mut Mounted, position| {
        let mut sent = window.finger(&view, touch::Event::FingerPressed { id, position });
        sent.extend(window.finger(&view, touch::Event::FingerLifted { id, position }));
        sent
    };
    assert_eq!(tap(&mut window, ring.center()), []);
    assert_eq!(window.open_menu(), None);
    let turned = Message::Chose("Switch", "true".into());
    assert_eq!(tap(&mut window, ring.center()), [turned]);
    // And a tap on what opened the list closes it, and opens it no more
    let (mut window, _) = opened_by_a_finger();
    assert_eq!(tap(&mut window, paper.center()), []);
    assert_eq!(window.open_menu(), None);
}

// A finger that goes down outside an open list closes it, and is no finger of the
// page's: it scrolls nothing until it goes down again.
#[test]
fn a_finger_that_closed_a_menu_does_not_scroll_the_page() {
    let view = || -> Element<'static, Message> { long_page().into() };
    let (mut window, _) = opened_by_a_finger();
    let top = |window: &mut Mounted| {
        let mut read = Offsets {
            to: Vec::new(),
            found: Vec::new(),
        };
        window.operate(&view, &mut read);
        read.found[0]
    };
    let id = touch::Finger(2);
    let draw = |window: &mut Mounted| {
        let mut position = Point::new(50.0, 450.0);
        let mut sent = window.finger(&view, touch::Event::FingerPressed { id, position });
        for _ in 0..10 {
            position.y -= 20.0;
            let moved = touch::Event::FingerMoved { id, position };
            sent.extend(window.finger(&view, moved));
        }
        sent.extend(window.finger(&view, touch::Event::FingerLifted { id, position }));
        assert_eq!(sent, []);
    };
    draw(&mut window);
    assert_eq!(top(&mut window), 0.0);
    assert_eq!(window.open_menu(), None);
    draw(&mut window);
    assert!(top(&mut window) > 100.0, "the next one scrolls it");
}
