// SPDX-License-Identifier: GPL-3.0-only
//! The "show the rest" row of a menu ([`Row::More`]): hidden until expanded,
//! expanded in place without closing or widening the menu, keyed uniquely.
use super::*;
use crate::menu::MenuItem;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::{
    mouse,
    widget::{Operation, operation},
};
use cosmic::iced::runtime::{UserInterface, user_interface};
use cosmic::iced::{Event, keyboard};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
enum Message {
    Path(Vec<usize>),
    Close(usize),
    Action(&'static str),
    Dismiss,
    NoFit(usize),
    Expand(usize, bool),
}

fn item(label: &'static str) -> MenuItem<Message> {
    MenuItem::new(label, Message::Action(label))
}
fn icon(name: &'static str) -> widget::icon::Handle {
    widget::icon::from_name(name).handle()
}
const LONG: &str = "A hidden choice with a label much longer than the shown rows";

/// The newest model of each family, and the rest behind a More
fn models() -> Menu<Message> {
    Menu::new()
        .item(item("Opus 5.5"))
        .item(item("Sonnet 5.5"))
        .more(
            "Show older models",
            Menu::new().item(item("Opus 5.1")).item(item(LONG)),
        )
}
fn more_expansion(path: &[usize]) -> usize {
    expansion_key(path, more_key(None, "Show older models", 0))
}
fn surface(menu: Menu<Message>, anchors: &Anchors, expanded: &[usize]) -> MenuSurface<Message> {
    MenuSurface::new(menu, icon, anchors.clone(), "more".into()).disclosures(
        expanded.iter().copied().collect::<BTreeSet<_>>(),
        Message::Expand,
    )
}
fn view(
    anchors: &Anchors,
    menu: Menu<Message>,
    path: Vec<usize>,
    expanded: &[usize],
) -> crate::popup::Host<'static, Message> {
    let trigger = anchors.trigger("more-source", widget::space().width(40).height(20));
    let base = widget::column(vec![widget::space().height(Length::Fill).into(), trigger])
        .height(Length::Fill);
    let panels = surface(menu, anchors, expanded)
        .root_candidates(vec![AnchorCandidate::new(
            Side::Above,
            Alignment::StartBounded,
        )])
        .panels(Id::new("more-source"), path, Message::Path, |message| {
            message
        });
    crate::popup::host(base)
        .anchors(anchors.clone())
        .chain(panels)
        .on_close(Message::Close)
        .on_dismiss(Message::Dismiss)
        .on_no_fit(Message::NoFit)
}
#[derive(Default)]
struct Probe {
    focused: Vec<Id>,
    rows: Vec<Id>,
    texts: Vec<String>,
}
impl Operation for Probe {
    fn text(&mut self, _: Option<&Id>, _: Rectangle, text: &str) {
        self.texts.push(text.to_owned());
    }
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _: Rectangle, state: &mut dyn operation::Focusable) {
        if let Some(id) = id {
            self.rows.push(id.clone());
            if state.is_focused() {
                self.focused.push(id.clone());
            }
        }
    }
}
const WINDOW: Size = Size::new(900.0, 600.0);
fn inspect(
    anchors: &Anchors,
    menu: Menu<Message>,
    expanded: &[usize],
    cache: user_interface::Cache,
    renderer: &mut cosmic::Renderer,
) -> (user_interface::Cache, Probe) {
    let mut ui = UserInterface::build(
        view(anchors, menu, vec![], expanded),
        WINDOW,
        cache,
        renderer,
    );
    let mut probe = Probe::default();
    ui.operate(renderer, &mut probe);
    (ui.into_cache(), probe)
}
fn press(
    anchors: &Anchors,
    menu: Menu<Message>,
    expanded: &[usize],
    cache: user_interface::Cache,
    renderer: &mut cosmic::Renderer,
    key: keyboard::Key,
) -> (user_interface::Cache, Vec<Message>) {
    let mut ui = UserInterface::build(
        view(anchors, menu, vec![], expanded),
        WINDOW,
        cache,
        renderer,
    );
    let mut messages = Vec::new();
    ui.update(
        &[Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })],
        mouse::Cursor::Unavailable,
        renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut messages,
    );
    (ui.into_cache(), messages)
}
fn shows(probe: &Probe, text: &str) -> bool {
    probe.texts.iter().any(|shown| shown == text)
}
/// Whether the menu has the More row labelled `label`: its label is rich
/// text, which the text operation does not report, so it is found by its row
fn has_more_row(probe: &Probe, label: &str) -> bool {
    probe
        .rows
        .contains(&row_id("more", &[], more_key(None, label, 0)))
}
/// The root panel's preferred size when measured
fn measure(menu: Menu<Message>, expanded: &[usize], renderer: &cosmic::Renderer) -> Size {
    surface(menu, &Anchors::default(), expanded)
        .panels(Id::new("more-source"), vec![], Message::Path, |m| m)
        .remove(0)
        .stages
        .remove(0)
        .content
        .query(Level::Preferred, renderer)
        .preferred
}

#[test]
fn hidden_rows_are_not_shown_until_the_more_row_is_expanded() {
    let mut renderer = renderer();
    let anchors = Anchors::default();
    let (_, collapsed) = inspect(&anchors, models(), &[], Default::default(), &mut renderer);
    assert!(shows(&collapsed, "Opus 5.5") && shows(&collapsed, "Sonnet 5.5"));
    assert!(has_more_row(&collapsed, "Show older models"));
    assert!(!shows(&collapsed, "Opus 5.1") && !shows(&collapsed, LONG));
    let anchors = Anchors::default();
    let open = [more_expansion(&[])];
    let (_, expanded) = inspect(&anchors, models(), &open, Default::default(), &mut renderer);
    assert!(shows(&expanded, "Opus 5.5") && shows(&expanded, "Opus 5.1") && shows(&expanded, LONG));
    assert!(
        !has_more_row(&expanded, "Show older models"),
        "an expanded More row is removed, not kept as a header"
    );
}

#[test]
fn a_menu_without_disclosure_state_shows_every_row() {
    let anchors = Anchors::default();
    let mut renderer = renderer();
    let panels = MenuSurface::new(models(), icon, anchors.clone(), "more".into()).panels(
        Id::new("more-source"),
        vec![],
        Message::Path,
        |m| m,
    );
    let trigger = anchors.trigger("more-source", widget::space().width(40).height(20));
    let base = widget::column(vec![widget::space().height(Length::Fill).into(), trigger])
        .height(Length::Fill);
    let host = crate::popup::host(base)
        .anchors(anchors)
        .chain(panels)
        .on_close(Message::Close);
    let mut ui = UserInterface::build(host, WINDOW, Default::default(), &mut renderer);
    let mut probe = Probe::default();
    ui.operate(&renderer, &mut probe);
    assert!(shows(&probe, "Opus 5.1") && !has_more_row(&probe, "Show older models"));
}

#[test]
fn expanding_changes_the_height_and_never_the_width() {
    let renderer = renderer();
    let collapsed = measure(models(), &[], &renderer);
    let expanded = measure(models(), &[more_expansion(&[])], &renderer);
    assert_eq!(
        collapsed.width, expanded.width,
        "the collapsed card already allows for the longest hidden label"
    );
    assert!(
        expanded.height > collapsed.height,
        "two rows replace the one More row: {} vs {}",
        expanded.height,
        collapsed.height
    );
    let without = measure(
        Menu::new().item(item("Opus 5.5")).item(item("Sonnet 5.5")),
        &[],
        &renderer,
    );
    assert!(
        collapsed.width > without.width,
        "the hidden long label widens the card from the start"
    );
    assert!(models().width() > crate::menu::MENU_MIN_WIDTH);
}

/// Where a card's rows are across, and its scrollbar's column if it scrolls
#[derive(Default)]
struct Across {
    rows: Vec<Rectangle>,
    scroll: Option<Rectangle>,
}
impl Operation for Across {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        visit(self);
    }
    fn focusable(&mut self, _: Option<&Id>, bounds: Rectangle, _: &mut dyn operation::Focusable) {
        self.rows.push(bounds);
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        _: cosmic::iced::Vector,
        _: &mut dyn operation::Scrollable,
    ) {
        self.scroll = Some(bounds);
    }
}

/// The card of `surface` with the row keys `path` open in it, laid out
/// alone in the form of `level`, as wide as it asks to be: that width, and
/// where its rows and its scrollbar are, from the card's left edge. `inline`
/// is how many of the open submenus are drawn inside the card.
fn card(
    surface: MenuSurface<Message>,
    path: &[usize],
    inline: usize,
    level: Level,
    renderer: &cosmic::Renderer,
) -> (f32, Across) {
    use cosmic::iced::advanced::{Layout, Widget, layout::Limits, widget::Tree};
    let shadow = crate::popup_surface::shadow_padding();
    let root = surface
        .panels(Id::new("source"), path.to_vec(), Message::Path, |m| m)
        .remove(0);
    let mut stages = match inline {
        0 => root.stages,
        inline => root.into_embedded().remove(inline - 1),
    };
    let stage = stages.remove(if level == Level::Mild { 1 } else { 0 });
    let wanted = stage.content.query(level, renderer).preferred;
    // Lower than the rows need, for the form that scrolls
    let height = if level == Level::Mild {
        72.0 + shadow.top + shadow.bottom
    } else {
        wanted.height
    };
    let mut root = layout::stages(vec![stage]);
    let mut tree = Tree::empty();
    let node = root.layout(
        &mut tree,
        renderer,
        &Limits::new(Size::ZERO, Size::new(wanted.width, height)),
    );
    let mut across = Across::default();
    root.operate(&mut tree, Layout::new(&node), renderer, &mut across);
    for bounds in across.rows.iter_mut().chain(&mut across.scroll) {
        bounds.x -= shadow.left;
    }
    assert_eq!(across.scroll.is_some(), level == Level::Mild);
    (wanted.width - shadow.left - shadow.right, across)
}

/// The scrollbar's column is counted in the width of a card with a "show
/// the rest" row, and it is room and not an empty strip. In the form that
/// fits the rows take the whole inside of the card, as far from its right
/// edge as from its left; in the form that scrolls they end where the
/// scrollbar begins. The card is as wide in both. So it is for a card whose
/// width its caller gave exactly: nothing comes out of that width while the
/// card fits, and the scrollbar's column does when it scrolls, as in any
/// card that scrolls.
#[test]
fn a_card_that_fits_has_no_empty_column_and_one_that_scrolls_covers_no_row() {
    let renderer = renderer();
    let inset = Kind::Popup.inset().left;
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for exactly in [None, Some(300.0)] {
            let widths = [Level::Preferred, Level::Mild].map(|level| {
                let surface = surface(models(), &Anchors::default(), &[]);
                let surface = match exactly {
                    Some(width) => surface.preferred_width(width),
                    None => surface,
                };
                let (width, across) = card(surface, &[], 0, level, &renderer);
                let said = format!("{exactly:?} wide, {level:?} at {size:?}");
                assert_eq!(across.rows.len(), 3, "{said}");
                let inside_ends = width - inset;
                let rows_end = match across.scroll {
                    None => inside_ends,
                    Some(scroll) => {
                        assert_eq!(scroll.x + scroll.width, inside_ends, "{said}");
                        inside_ends - SCROLLBAR
                    }
                };
                for row in &across.rows {
                    assert_eq!((row.x, row.x + row.width), (inset, rows_end), "{said}");
                }
                width
            });
            assert_eq!(widths[0], widths[1], "the card's two forms at {size:?}");
            if let Some(exactly) = exactly {
                assert_eq!(widths[0], exactly, "at {size:?}");
            }
        }
    }
}

/// A card counts the scrollbar's column only if it can reveal rows itself.
/// A submenu with a "show the rest" row that opens beside its menu has a
/// card of its own, and what it reveals changes nothing of its parent's:
/// that is as wide as it would be if the submenu had nothing to reveal. The
/// same submenu drawn inside the card makes the card taller when it reveals
/// its rows, so there the column is counted; but not while it is closed and
/// another is open inside the card.
#[test]
fn only_a_card_that_can_reveal_rows_counts_the_scrollbars_column() {
    let renderer = renderer();
    const FOLDER: &str = "Models of each family by their age";
    const OTHER: &str = "Notes";
    let menu = |models| {
        Menu::new()
            .item(item("Settings"))
            .folder(FOLDER, models)
            .folder(OTHER, Menu::new().item(item("All notes")))
    };
    let hiding = || menu(models());
    // The same rows with none hidden, so as wide as the other can become
    let shown = || {
        let all = ["Opus 5.5", "Sonnet 5.5", "Opus 5.1", LONG];
        menu(all.into_iter().map(item).fold(Menu::new(), Menu::item))
    };
    let width = |menu, path: &[usize], inline| {
        let surface = surface(menu, &Anchors::default(), &[]);
        card(surface, path, inline, Level::Preferred, &renderer).0
    };
    let open = [row_key(FOLDER, true, 0)];
    let other = [row_key(OTHER, true, 0)];
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for (path, inline, column) in [
            (&[][..], 0, 0.0),
            (&open[..], 0, 0.0),
            (&open[..], 1, SCROLLBAR),
            (&other[..], 1, 0.0),
        ] {
            assert_eq!(
                width(hiding(), path, inline) - width(shown(), path, inline),
                column,
                "{path:?} open, {inline} inline, at {size:?}"
            );
        }
    }
}

/// A surface that was given no disclosures shows every hidden row from the
/// start, and has no "show the rest" row to press. So its card reveals
/// nothing: it is as wide as the same rows in a menu that hides none, with
/// no scrollbar's column, and the label of the row it never shows is not
/// measured.
#[test]
fn a_card_with_no_disclosures_is_as_wide_as_its_rows_need() {
    let renderer = renderer();
    let shown = || Menu::new().item(item("Opus 5.5"));
    let hiding = shown().more(LONG, Menu::new().item(item("Opus 5.1")));
    let all = shown().item(item("Opus 5.1"));
    let [hiding, all] = [hiding, all].map(|menu| {
        let surface = MenuSurface::new(menu, icon, Anchors::default(), "more".into());
        card(surface, &[], 0, Level::Preferred, &renderer).0
    });
    assert_eq!(hiding, all);
}

#[test]
fn activating_more_expands_in_place_keeps_the_menu_open_and_focuses_the_first_revealed_row() {
    let mut renderer = renderer();
    let anchors = Anchors::default();
    // Collapsed with the More row first, so Down makes it the keyboard's
    // target
    let menu = || {
        Menu::new().more(
            "Show older models",
            Menu::new().item(item("Opus 5.1")).item(item("Opus 4")),
        )
    };
    let more_id = row_id("more", &[], more_key(None, "Show older models", 0));
    let more_is_the_target = |renderer: &mut _| {
        let (cache, _) = inspect(&anchors, menu(), &[], Default::default(), renderer);
        let down = keyboard::Key::Named(keyboard::key::Named::ArrowDown);
        press(&anchors, menu(), &[], cache, renderer, down).0
    };
    let cache = more_is_the_target(&mut renderer);
    let (_, probe) = inspect(&anchors, menu(), &[], cache, &mut renderer);
    assert_eq!(probe.focused, [more_id], "More is the first target");
    for key in [
        keyboard::Key::Named(keyboard::key::Named::Enter),
        keyboard::Key::Character(" ".into()),
    ] {
        let cache = more_is_the_target(&mut renderer);
        let (_, messages) = press(&anchors, menu(), &[], cache, &mut renderer, key.clone());
        assert_eq!(
            messages,
            [Message::Expand(more_expansion(&[]), true)],
            "{key:?} expands and does not close or act"
        );
    }
    // The window applies it and rebuilds with the state
    let cache = more_is_the_target(&mut renderer);
    let (_, probe) = inspect(
        &anchors,
        menu(),
        &[more_expansion(&[])],
        cache,
        &mut renderer,
    );
    assert_eq!(
        probe.focused,
        [row_id("more", &[], row_key("Opus 5.1", false, 0))],
        "focus goes to the first revealed row"
    );
}

#[test]
fn more_keys_are_unique_across_kinds_labels_submenus_and_nested_disclosures() {
    let rows = Menu::<Message>::new()
        .item(item("More"))
        .folder("More", Menu::new())
        .more("More", Menu::new())
        .more("More", Menu::new());
    let shown = level(&rows, &[], &|_| false, false);
    let unique: BTreeSet<_> = shown.keys.iter().collect();
    assert_eq!(unique.len(), 4, "{:?}", shown.keys);
    // The same More in different menus is a different disclosure
    let key = more_key(None, "More", 0);
    let sub = row_key("Options", true, 0);
    assert_ne!(expansion_key(&[], key), expansion_key(&[sub], key));
    assert_ne!(
        expansion_key(&[sub], key),
        expansion_key(&[sub, row_key("Deeper", true, 0)], key)
    );
    // A More among the rows a More reveals is not its parent
    assert_ne!(more_key(None, "More", 0), more_key(Some(key), "More", 0));
    // The expansion of the root's More leaves a same-named More in a submenu closed
    let menu = Menu::<Message>::new()
        .more("More", Menu::new().item(item("Root rest")))
        .folder(
            "Options",
            Menu::new()
                .item(item("Shown"))
                .more("More", Menu::new().item(item("Submenu rest"))),
        );
    let expanded: BTreeSet<_> = [expansion_key(&[], key)].into();
    let root = level(&menu, &[], &|k| expanded.contains(&k), false);
    assert_eq!(root.menu.outline()[0], "Root rest");
    let Some(Row::Folder(_, submenu)) = menu.rows().get(1) else {
        unreachable!()
    };
    let inner = level(submenu, &[sub], &|k| expanded.contains(&k), false);
    assert_eq!(inner.menu.outline(), ["Shown", "More …", "  Submenu rest"]);
    assert!(
        !inner.menu.outline().contains(&"Submenu rest".to_owned()),
        "the submenu's More stays closed"
    );
}

#[test]
fn revealed_rows_join_the_group_where_the_more_row_was() {
    let menu = Menu::<Message>::new()
        .item(item("First"))
        .more(
            "Rest",
            Menu::new()
                .item(item("Second"))
                .divider()
                .item(item("Third")),
        )
        .divider()
        .item(item("Last"));
    let key = more_key(None, "Rest", 0);
    let shown = level(&menu, &[], &|k| k == expansion_key(&[], key), false);
    assert_eq!(
        shown.menu.outline(),
        ["First", "Second", "—", "Third", "—", "Last"]
    );
    assert_eq!(shown.keys.len(), 6);
}
