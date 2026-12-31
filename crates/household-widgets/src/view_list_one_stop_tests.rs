// SPDX-License-Identifier: GPL-3.0-only

//! A `.one_stop()` list in a mounted window: one Tab stop over its rows, arrow
//! / Home / End / Page Up / Page Down movement across 5,000 rows of varying
//! heights, reconciliation when rows go or return, hover-only toggles, clicks
//! and right presses, single focus outline, rename text fields, background
//! windows, `View::problems`, and assistive-technology nodes.

use super::*;
use crate::short_text_box::ShortTextBox;
use crate::test_renderer::renderer;
use crate::window::fixture::{Mounted, key_down, typing};
use cosmic::Element;
use cosmic::iced::advanced::widget::operation::{Focusable, Scrollable};
use cosmic::iced::advanced::widget::{Id, Operation};
use cosmic::iced::keyboard::{self, Modifiers, key::Named};
use cosmic::iced::{Event, Point, Rectangle, Size, mouse, window as native_window};
use cosmic::widget::icon;
use imbl::Vector;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

#[expect(
    clippy::disallowed_methods,
    reason = "test-only column width measure for mounted one-stop list tests"
)]
const COL_MAX: Measure = Measure::named("ONE_STOP_MAX", 420.0);
#[expect(
    clippy::disallowed_methods,
    reason = "test-only column width measure for mounted one-stop list tests"
)]
const COL_MIN: Measure = Measure::named("ONE_STOP_MIN", 220.0);

const STAR_SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><polygon points='8,1 10,6 15,6 11,9 12,15 8,12 4,15 5,9 1,6 6,6' fill='black'/></svg>";
const ACTION_SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><rect x='2' y='2' width='12' height='12' fill='black'/></svg>";

fn test_star_icon() -> icon::Handle {
    icon::from_svg_bytes(STAR_SVG).symbolic(true)
}

fn test_action_icon() -> icon::Handle {
    icon::from_svg_bytes(ACTION_SVG).symbolic(true)
}

const ROOM: Size = Size::new(460.0, 360.0);

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    List(ListAction),
    Open(String),
    Start(String),
    Star(String),
    Action(String),
    MenuCopy(String),
    MenuDelete(String),
    MenuNewFolder,
    Before,
    After,
    HeadingAdd,
    HeadingEdit(crate::short_text_box::Action),
    PageEdit(crate::short_text_box::Action),
    RenameEdit(crate::short_text_box::Action),
    RenameSubmit(String),
    OutsideEdit(crate::short_text_box::Action),
}

#[derive(Clone)]
struct Entry {
    key: String,
    title: String,
    detail: Option<String>,
    two_line_name: bool,
    starred: bool,
    hidden: bool,
    kind: EntryKind,
    has_controls: bool,
    has_menu: bool,
    has_delete_menu: bool,
    has_new_folder_menu: bool,
    rename_id: Option<Id>,
    disabled: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Opens,
    Shows,
    Starts,
    Rename,
    NoStop,
}

impl Entry {
    fn opens(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            detail: None,
            two_line_name: false,
            starred: false,
            hidden: false,
            kind: EntryKind::Opens,
            has_controls: false,
            has_menu: false,
            has_delete_menu: false,
            has_new_folder_menu: false,
            rename_id: None,
            disabled: None,
        }
    }
}

struct App {
    state: ListState,
    groups: Vec<(&'static str, Vector<Entry>)>,
    show_list: bool,
    with_beside: bool,
    with_outside_editor: Option<Id>,
    heading_button: bool,
    heading_entry: Option<Id>,
    page_entry: Option<Id>,
    heading_box: ShortTextBox,
    heading_ref: &'static ShortTextBox,
    page_box: ShortTextBox,
    page_ref: &'static ShortTextBox,
    rename_box: ShortTextBox,
    rename_ref: &'static ShortTextBox,
    outside_box: ShortTextBox,
    outside_ref: &'static ShortTextBox,
    close_rename_on_submit: bool,
    new_folder_rename_id: Option<Id>,
}

impl App {
    fn new(groups: Vec<(&'static str, Vector<Entry>)>) -> Self {
        let heading_box = ShortTextBox::new();
        let heading_ref = Box::leak(Box::new(ShortTextBox::new()));
        let page_box = ShortTextBox::new();
        let page_ref = Box::leak(Box::new(ShortTextBox::new()));
        let rename_box = ShortTextBox::starting_with("oak");
        let rename_ref = Box::leak(Box::new(ShortTextBox::starting_with("oak")));
        let outside_box = ShortTextBox::new();
        let outside_ref = Box::leak(Box::new(ShortTextBox::new()));
        Self {
            state: ListState::new(),
            groups,
            show_list: true,
            with_beside: false,
            with_outside_editor: None,
            heading_button: false,
            heading_entry: None,
            page_entry: None,
            heading_box,
            heading_ref,
            page_box,
            page_ref,
            rename_box,
            rename_ref,
            outside_box,
            outside_ref,
            close_rename_on_submit: false,
            new_folder_rename_id: None,
        }
    }

    fn apply_heading(&mut self, action: crate::short_text_box::Action) {
        self.heading_box.perform(action);
        self.heading_ref = Box::leak(Box::new(ShortTextBox::starting_with(
            self.heading_box.value(),
        )));
    }

    fn apply_page(&mut self, action: crate::short_text_box::Action) {
        self.page_box.perform(action);
        self.page_ref = Box::leak(Box::new(ShortTextBox::starting_with(self.page_box.value())));
    }

    fn apply_rename(&mut self, action: crate::short_text_box::Action) {
        self.rename_box.perform(action);
        self.rename_ref = Box::leak(Box::new(ShortTextBox::starting_with(
            self.rename_box.value(),
        )));
    }

    fn apply_outside(&mut self, action: crate::short_text_box::Action) {
        self.outside_box.perform(action);
        self.outside_ref = Box::leak(Box::new(ShortTextBox::starting_with(
            self.outside_box.value(),
        )));
    }

    fn remove_key(&mut self, key: &str) {
        for (_, entries) in &mut self.groups {
            if let Some(at) = entries.iter().position(|e| e.key == key) {
                entries.remove(at);
                break;
            }
        }
    }

    fn view(&self) -> Element<'static, Msg> {
        let heading_button = self.heading_button;
        let rename_ref = self.rename_ref;
        let make_row = move |entry: &Entry| -> Part<'static, Msg> {
            let key = entry.key.clone();
            if entry.kind == EntryKind::NoStop {
                return Label::new(entry.title.clone()).into_part();
            }
            if entry.kind == EntryKind::Rename {
                let submit_key = key.clone();
                let mut entry_box = TextEntry::new(rename_ref, Msg::RenameEdit)
                    .on_submit(Msg::RenameSubmit(submit_key));
                if let Some(id) = &entry.rename_id {
                    entry_box = entry_box.id(id.clone());
                }
                return row(
                    Kind::DenseRow,
                    [entry_box.called("Rename").into_part().grows()],
                )
                .grows()
                .named(key);
            }
            let mut row = match entry.kind {
                EntryKind::Opens => ListRow::opens(entry.title.clone(), Msg::Open(key.clone())),
                EntryKind::Shows => ListRow::shows(entry.title.clone()),
                EntryKind::Starts => ListRow::starts(entry.title.clone(), Msg::Start(key.clone())),
                EntryKind::Rename | EntryKind::NoStop => unreachable!(),
            };
            if let Some(detail) = &entry.detail {
                row = row.detail(detail.clone()).detail_under();
            }
            if entry.two_line_name {
                row = row.name_lines(2);
            }
            if entry.has_controls {
                row = row
                    .toggle(RowToggle::new(
                        test_star_icon(),
                        "Favourite",
                        entry.starred,
                        ["Add to favourites", "Remove from favourites"],
                        Msg::Star(key.clone()),
                    ))
                    .button(RowAction::new(
                        test_action_icon(),
                        "Open terminal",
                        Msg::Action(key.clone()),
                    ))
                    .more();
            }
            if entry.has_new_folder_menu {
                row = row.menu(Menu::new().item(MenuItem::new("New folder", Msg::MenuNewFolder)));
            } else if entry.has_delete_menu {
                row = row
                    .menu(Menu::new().item(MenuItem::new("Delete", Msg::MenuDelete(key.clone()))));
            } else if entry.has_menu {
                row = row.menu(Menu::new().item(MenuItem::new("Copy", Msg::MenuCopy(key.clone()))));
            }
            if let Some(reason) = entry.disabled {
                row = row.disabled(reason);
            }
            row.into_part()
        };

        let heading_entry = self.heading_entry.clone();
        let heading_ref = self.heading_ref;
        let groups: Vec<Group<'static, Msg>> = self
            .groups
            .iter()
            .enumerate()
            .map(|(gi, (id, entries))| {
                let heading: Part<'static, Msg> = if let Some(entry_id) = &heading_entry
                    && gi == 0
                {
                    row(
                        Kind::Toolbar,
                        [
                            Label::new(*id).into_part().grows(),
                            TextEntry::new(heading_ref, Msg::HeadingEdit)
                                .id(entry_id.clone())
                                .called("Filter")
                                .into_part(),
                            ActionButton::tertiary("Add", Msg::HeadingAdd).into_part(),
                        ],
                    )
                } else if heading_button && gi == 0 {
                    row(
                        Kind::Toolbar,
                        [
                            Label::new(*id).into_part().grows(),
                            ActionButton::tertiary("Add", Msg::HeadingAdd).into_part(),
                        ],
                    )
                } else {
                    Label::new(*id).into_part()
                };
                let group = Group::new(Kind::SettingsSection, *id).heading(heading);
                let owned: Vec<Entry> = entries.iter().cloned().collect();
                group.items_where(
                    owned,
                    |e| e.key.clone(),
                    |e| !e.hidden,
                    move |e| make_row(&e),
                )
            })
            .collect();

        let width = ColumnWidth::between(COL_MIN, COL_MAX);
        let list_part: Part<'static, Msg> = if !self.show_list {
            Label::new("Other page").into_part()
        } else if let Some(page_entry_id) = &self.page_entry {
            let page_entry_id = page_entry_id.clone();
            let page_ref = self.page_ref;
            list(&self.state, Msg::List)
                .one_stop()
                .groups(groups)
                .in_a_page(width, move |columns| {
                    column(
                        Kind::GroupSeparate,
                        [
                            TextEntry::new(page_ref, Msg::PageEdit)
                                .id(page_entry_id)
                                .called("Page note")
                                .named("page-entry"),
                            columns,
                        ],
                    )
                })
                .grows()
                .named("list")
                .into_part()
        } else {
            list(&self.state, Msg::List)
                .one_stop()
                .groups(groups)
                .in_one_column(width)
                .grows()
                .named("list")
                .into_part()
        };
        let root: Part<'static, Msg> = if let Some(editor_id) = &self.with_outside_editor {
            column(
                Kind::GroupSeparate,
                [
                    TextEntry::new(self.outside_ref, Msg::OutsideEdit)
                        .id(editor_id.clone())
                        .called("Search")
                        .named("outside-editor"),
                    list_part,
                ],
            )
        } else if self.with_beside {
            column(
                Kind::GroupSeparate,
                [
                    ActionButton::secondary("Before", Msg::Before)
                        .named("before")
                        .into_part(),
                    list_part,
                    ActionButton::secondary("After", Msg::After)
                        .named("after")
                        .into_part(),
                ],
            )
        } else {
            list_part
        };
        stages([] as [Part<'static, Msg>; 0], root).into()
    }
}

/// Inspects the list's scrollable viewport, scroll offset, and focused stops.
#[derive(Default)]
struct Inspect {
    scroll_to: Option<f32>,
    view: Rectangle,
    top: f32,
    stops: Vec<(Option<Id>, Rectangle)>,
    focused: Option<(usize, Option<Id>, Rectangle)>,
    focused_count: usize,
}

impl Operation for Inspect {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        bounds: Rectangle,
        _: Rectangle,
        at: cosmic::iced::Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some(y) = self.scroll_to {
            state.scroll_to(cosmic::iced::widget::scrollable::AbsoluteOffset {
                x: None,
                y: Some(y),
            });
        }
        self.view = bounds;
        self.top = at.y;
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        let index = self.stops.len();
        if state.is_focused() {
            self.focused_count += 1;
            self.focused = Some((index, id.cloned(), bounds));
        }
        self.stops.push((id.cloned(), bounds));
    }
}

/// Runs a mounted window over a `Rc<RefCell<App>>` (for item-based lists).
struct Harness {
    app: Rc<RefCell<App>>,
    window: Mounted,
}

impl Harness {
    fn new(app: App) -> Self {
        Self::with_window(app, Mounted::new(ROOM))
    }

    fn with_window(app: App, window: Mounted) -> Self {
        let mut h = Self {
            app: Rc::new(RefCell::new(app)),
            window,
        };
        h.settle(|_, _| Vec::new());
        h
    }

    fn settle(
        &mut self,
        act: impl FnOnce(&mut Mounted, &dyn Fn() -> Element<'static, Msg>) -> Vec<Msg>,
    ) -> Vec<Msg> {
        let app = self.app.clone();
        let view = move || app.borrow().view();
        let mut others = Vec::new();
        let mut sent = act(&mut self.window, &view);
        for _ in 0..30 {
            for message in std::mem::take(&mut sent) {
                match message {
                    Msg::List(action) => {
                        drop(self.app.borrow_mut().state.update::<Msg>(action));
                    }
                    Msg::HeadingEdit(action) => {
                        self.app.borrow_mut().apply_heading(action);
                    }
                    Msg::PageEdit(action) => {
                        self.app.borrow_mut().apply_page(action);
                    }
                    Msg::RenameEdit(action) => {
                        self.app.borrow_mut().apply_rename(action);
                    }
                    Msg::OutsideEdit(action) => {
                        self.app.borrow_mut().apply_outside(action);
                    }
                    Msg::MenuDelete(key) => {
                        self.app.borrow_mut().remove_key(&key);
                        others.push(Msg::MenuDelete(key));
                    }
                    Msg::MenuNewFolder => {
                        let mut app = self.app.borrow_mut();
                        if let Some(rename_id) = app.new_folder_rename_id.clone() {
                            let mut entry = Entry::opens("new-folder", "");
                            entry.kind = EntryKind::Rename;
                            entry.rename_id = Some(rename_id.clone());
                            app.groups[0].1.push_back(entry);
                            app.state
                                .focus_in_hand("new-folder", RowFocus::Control(rename_id));
                        }
                        others.push(Msg::MenuNewFolder);
                    }
                    Msg::RenameSubmit(key) => {
                        let close = self.app.borrow().close_rename_on_submit;
                        if close {
                            let mut app = self.app.borrow_mut();
                            let title = app.rename_box.value().to_owned();
                            for (_, entries) in &mut app.groups {
                                if let Some(e) = entries.iter_mut().find(|e| e.key == key) {
                                    e.kind = EntryKind::Opens;
                                    e.title = title.clone();
                                }
                            }
                        }
                        others.push(Msg::RenameSubmit(key));
                    }
                    other => others.push(other),
                }
            }
            sent = self.window.frame(&view, Instant::now());
            if sent.is_empty() {
                return others;
            }
        }
        panic!("one-stop list view kept publishing messages without settling");
    }

    fn inspect(&mut self) -> Inspect {
        let mut probe = Inspect::default();
        self.settle(|w, v| {
            w.operate(v, &mut probe);
            Vec::new()
        });
        probe
    }

    fn scroll_to(&mut self, y: f32) {
        self.settle(|w, v| {
            let mut probe = Inspect {
                scroll_to: Some(y),
                ..Inspect::default()
            };
            w.operate(v, &mut probe);
            Vec::new()
        });
    }

    fn tab(&mut self, backwards: bool) {
        self.settle(|w, v| {
            w.tab(v, backwards);
            Vec::new()
        });
    }

    fn key(&mut self, named: Named) -> Vec<Msg> {
        self.settle(|w, v| w.key(v, named))
    }

    fn send(&mut self, events: &[Event]) -> Vec<Msg> {
        self.settle(|w, v| w.send(v, events))
    }

    fn press(&mut self, at: Point, button: mouse::Button) -> Vec<Msg> {
        self.settle(|w, v| w.press(v, at, button))
    }

    fn drawn(&mut self) -> Vec<u8> {
        let app = self.app.clone();
        let view = move || app.borrow().view();
        self.window.drawn(&view)
    }

    fn focused_in_sight(&mut self) -> Rectangle {
        let probe = self.inspect();
        let (_, _, bounds) = probe.focused.expect("a row is focused");
        let seen_top = bounds.y - probe.top;
        let seen_bottom = seen_top + bounds.height;
        assert!(
            seen_top >= probe.view.y - 1.0 && seen_bottom <= probe.view.y + probe.view.height + 1.0,
            "focused row [{seen_top}..{seen_bottom}] outside view [{}..{}] (top={})",
            probe.view.y,
            probe.view.y + probe.view.height,
            probe.top,
        );
        bounds
    }
}

/// 5,000 rows of varying heights across two groups with headings, built lazily
/// for virtualised `Group::rows` mounted tests.
fn long_groups() -> &'static [(&'static str, Vector<Entry>); 2] {
    use std::sync::LazyLock;
    static GROUPS: LazyLock<[(&'static str, Vector<Entry>); 2]> = LazyLock::new(|| {
        let make = |range: std::ops::Range<usize>| -> Vector<Entry> {
            range
                .map(|i| {
                    let mut e = Entry::opens(format!("row-{i}"), format!("Row {i}"));
                    match i % 3 {
                        1 => {
                            e.detail = Some(format!("Detail line for row {i}"));
                        }
                        2 => {
                            e.title = format!(
                                "Long wrapping title for row {i} spanning two lines in this list"
                            );
                            e.detail = Some(format!("Two-line detail for row {i}"));
                            e.two_line_name = true;
                        }
                        _ => {}
                    }
                    e
                })
                .collect()
        };
        [
            ("first-half", make(0..2500)),
            ("second-half", make(2500..5000)),
        ]
    });
    &GROUPS
}

fn long_view(state: &ListState) -> Element<'static, Msg> {
    let groups = long_groups().iter().map(|(id, entries)| {
        Group::new(Kind::SettingsSection, *id)
            .heading(Label::new(*id))
            .rows(Rows::of(entries, |e| e.key.clone()), |entry| {
                let mut row = ListRow::opens(entry.title.clone(), Msg::Open(entry.key.clone()));
                if let Some(detail) = &entry.detail {
                    row = row.detail(detail.clone()).detail_under();
                }
                if entry.two_line_name {
                    row = row.name_lines(2);
                }
                row.into_part()
            })
    });
    let width = ColumnWidth::between(COL_MIN, COL_MAX);
    let listed = list(state, Msg::List)
        .one_stop()
        .groups(groups)
        .in_one_column(width)
        .grows()
        .named("long-list");
    stages([] as [Part<'static, Msg>; 0], listed.into_part()).into()
}

struct LongHarness {
    state: Rc<RefCell<ListState>>,
    window: Mounted,
}

impl LongHarness {
    fn new() -> Self {
        let mut h = Self {
            state: Rc::new(RefCell::new(ListState::new())),
            window: Mounted::new(ROOM),
        };
        h.settle(|_, _| Vec::new());
        h
    }

    fn settle(
        &mut self,
        act: impl FnOnce(&mut Mounted, &dyn Fn() -> Element<'static, Msg>) -> Vec<Msg>,
    ) -> Vec<Msg> {
        let state = self.state.clone();
        let view = move || long_view(&state.borrow());
        let mut others = Vec::new();
        let mut sent = act(&mut self.window, &view);
        for _ in 0..40 {
            for message in std::mem::take(&mut sent) {
                match message {
                    Msg::List(action) => {
                        drop(self.state.borrow_mut().update::<Msg>(action));
                    }
                    other => others.push(other),
                }
            }
            sent = self.window.frame(&view, Instant::now());
            if sent.is_empty() {
                return others;
            }
        }
        panic!("5,000-row list kept publishing without settling");
    }

    fn inspect(&mut self) -> Inspect {
        let mut probe = Inspect::default();
        self.settle(|w, v| {
            w.operate(v, &mut probe);
            Vec::new()
        });
        probe
    }

    fn scroll_to(&mut self, y: f32) {
        self.settle(|w, v| {
            let mut probe = Inspect {
                scroll_to: Some(y),
                ..Inspect::default()
            };
            w.operate(v, &mut probe);
            Vec::new()
        });
    }

    fn key(&mut self, named: Named) -> Vec<Msg> {
        self.settle(|w, v| w.key(v, named))
    }

    fn tab(&mut self, backwards: bool) {
        self.settle(|w, v| {
            w.tab(v, backwards);
            Vec::new()
        });
    }

    fn assert_in_sight(&mut self, expected_key: &str) {
        let probe = self.inspect();
        let (_, _, bounds) = probe.focused.expect("row in hand is focused");
        let seen_top = bounds.y - probe.top;
        let seen_bottom = seen_top + bounds.height;
        assert!(
            seen_top >= probe.view.y - 1.0 && seen_bottom <= probe.view.y + probe.view.height + 1.0,
            "{expected_key}: [{seen_top}..{seen_bottom}] outside [{}..{}] (top={})",
            probe.view.y,
            probe.view.y + probe.view.height,
            probe.top,
        );
        assert_eq!(self.key(Named::Enter), [Msg::Open(expected_key.to_owned())]);
    }
}

/// In a 5,000-row virtualised list of varying heights with group headings,
/// every navigation key (Down, Up, Home, End, PageDown, PageUp) passes over
/// headings and leaves the row in hand completely in sight, including when the
/// row in hand was scrolled far out of sight before the key.
#[test]
fn row_in_hand_stays_in_sight_across_5000_varying_rows() {
    let mut h = LongHarness::new();
    h.tab(false);
    h.assert_in_sight("row-0");

    // Step down and up.
    h.key(Named::ArrowDown);
    h.assert_in_sight("row-1");
    h.key(Named::ArrowUp);
    h.assert_in_sight("row-0");

    // End jumps across 5,000 varying-height rows and the second group heading.
    h.key(Named::End);
    h.assert_in_sight("row-4999");

    // Scroll far away to the very top while row-4999 is in hand, then press Up.
    h.scroll_to(0.0);
    h.key(Named::ArrowUp);
    h.assert_in_sight("row-4998");

    // PageUp steps roughly one viewport up and lands in sight.
    h.key(Named::PageUp);
    let probe = h.inspect();
    assert!(probe.focused.is_some());
    let opened = h.key(Named::Enter);
    let [Msg::Open(after_page_up)] = opened.as_slice() else {
        panic!("expected Open after PageUp, got {opened:?}");
    };
    let num: usize = after_page_up
        .strip_prefix("row-")
        .and_then(|s| s.parse().ok())
        .expect("row index");
    assert!(num < 4998 && num > 4950, "PageUp landed on row-{num}");
    h.assert_in_sight(after_page_up);

    // Home jumps back to row-0 and brings it into sight.
    h.key(Named::Home);
    h.assert_in_sight("row-0");

    // Scroll far away to the bottom while row-0 is in hand, then press Up
    // (clamped at row-0) — row-0 must STILL be brought back into sight.
    h.scroll_to(200_000.0);
    h.key(Named::ArrowUp);
    h.assert_in_sight("row-0");

    // PageDown moves forward across varying heights and stays in sight.
    h.key(Named::PageDown);
    let opened = h.key(Named::Enter);
    let [Msg::Open(after_page_down)] = opened.as_slice() else {
        panic!("expected Open after PageDown, got {opened:?}");
    };
    let num: usize = after_page_down
        .strip_prefix("row-")
        .and_then(|s| s.parse().ok())
        .expect("row index");
    assert!(num > 0 && num < 30, "PageDown landed on row-{num}");
    h.assert_in_sight(after_page_down);

    // Crossing the group boundary at row-2499 -> row-2500 skips the heading.
    h.state.borrow_mut().reveal("row-2499", Reveal::Start);
    h.settle(|_, _| Vec::new());
    // Move to row-2499 via click, then press Tab + Down.
    let probe = h.inspect();
    let click_at = Point::new(probe.view.center_x(), probe.view.y + 16.0);
    h.settle(|w, v| w.press(v, click_at, mouse::Button::Left));
    h.tab(false);
    let at_boundary = h.key(Named::Enter);
    assert_eq!(at_boundary, [Msg::Open("row-2499".into())]);
    h.key(Named::ArrowDown);
    h.assert_in_sight("row-2500");
}

/// Removing the row in hand hands focus to the next row (or previous at the
/// end); filtering to nothing and back gives it to the first row; adding rows
/// above keeps the same row in hand and moves nothing on screen.
#[test]
fn removing_filtering_and_prepending_rows_keeps_the_keyboard_and_place() {
    let entries: Vector<Entry> = (0..30)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Item {i}")))
        .collect();
    let mut h = Harness::new(App::new(vec![("items", entries)]));
    h.tab(false);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);

    // Remove r-1 (in the middle): r-2 takes focus and is in hand.
    h.app.borrow_mut().groups[0].1.remove(1);
    h.settle(|_, _| Vec::new());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);

    // Go to the end (r-29) and remove it: r-28 takes focus and is in hand.
    h.key(Named::End);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-29".into())]);
    let last = h.app.borrow().groups[0].1.len() - 1;
    h.app.borrow_mut().groups[0].1.remove(last);
    h.settle(|_, _| Vec::new());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-28".into())]);

    // Filter everything out, then bring it back: the list kept the keyboard
    // while empty, so the first row (r-0) receives focus automatically without Tab.
    for e in h.app.borrow_mut().groups[0].1.iter_mut() {
        e.hidden = true;
    }
    h.settle(|_, _| Vec::new());
    assert!(h.inspect().focused.is_none());
    for e in h.app.borrow_mut().groups[0].1.iter_mut() {
        e.hidden = false;
    }
    h.settle(|_, _| Vec::new());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);

    // Scroll down (Place::At), put r-12 in hand, and prepend 5 rows above:
    // r-12 keeps it and its on-screen y does not move.
    h.scroll_to(320.0);
    for _ in 0..11 {
        h.key(Named::ArrowDown);
    }
    // Now r-12 is in hand (r-1 was removed earlier, so index 11 is r-12).
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-12".into())]);
    let before_probe = h.inspect();
    let (_, _, before_box) = before_probe.focused.expect("r-12 focused");
    let before_screen_y = before_box.y - before_probe.top;
    for i in (0..5).rev() {
        h.app.borrow_mut().groups[0]
            .1
            .push_front(Entry::opens(format!("new-{i}"), format!("New {i}")));
    }
    h.settle(|_, _| Vec::new());
    let after_probe = h.inspect();
    let (_, _, after_box) = after_probe.focused.expect("r-12 still focused");
    let after_screen_y = after_box.y - after_probe.top;
    assert!(
        (after_screen_y - before_screen_y).abs() < 1.0,
        "screen moved: before={before_screen_y}, after={after_screen_y}"
    );
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-12".into())]);
}

/// Crop RGBA pixels inside `rect` from a `ROOM`-sized frame.
fn crop(pixels: &[u8], rect: Rectangle) -> Vec<u8> {
    let stride = ROOM.width as usize * 4;
    let x0 = (rect.x.max(0.0) as usize).min(ROOM.width as usize);
    let x1 = ((rect.x + rect.width).ceil() as usize).min(ROOM.width as usize);
    let y0 = (rect.y.max(0.0) as usize).min(ROOM.height as usize);
    let y1 = ((rect.y + rect.height).ceil() as usize).min(ROOM.height as usize);
    let mut out = Vec::new();
    for y in y0..y1 {
        let row = &pixels[y * stride..(y + 1) * stride];
        out.extend_from_slice(&row[x0 * 4..x1 * 4]);
    }
    out
}

/// Controls of other rows are no stops; heading controls stay stops; a
/// hover-only toggle is a stop in the row in hand and is drawn while it has
/// keyboard focus (with the pointer away from the window).
#[test]
fn other_row_controls_are_no_stops_and_hover_toggle_shows_on_focus() {
    let entries: Vector<Entry> = (0..4)
        .map(|i| {
            let mut e = Entry::opens(format!("r-{i}"), format!("Row {i}"));
            e.has_controls = true;
            e.has_menu = true;
            e
        })
        .collect();
    let mut app = App::new(vec![("items", entries)]);
    app.with_beside = true;
    app.heading_button = true;
    let mut h = Harness::new(app);

    let rest_frame = h.drawn();

    // Tab order: Before -> heading Add -> r-0 -> r-0 toggle -> r-0 action -> r-0 more -> After.
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Before]);

    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::HeadingAdd]);

    h.tab(false);
    let r0_focused_frame = h.drawn();
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);

    h.tab(false);
    let toggle_box = h.focused_in_sight();
    let toggle_focused_frame = h.drawn();
    // Compare only the toggle's own box: hidden at rest, visibly drawn while
    // the row has focus (no outline on toggle) and while the toggle has focus.
    assert_ne!(
        crop(&rest_frame, toggle_box),
        crop(&r0_focused_frame, toggle_box),
        "hover-only toggle must be visibly drawn while its row has focus"
    );
    assert_ne!(
        crop(&rest_frame, toggle_box),
        crop(&toggle_focused_frame, toggle_box),
        "hover-only toggle must be visibly drawn while it has focus"
    );
    assert_eq!(h.key(Named::Enter), [Msg::Star("r-0".into())]);

    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Action("r-0".into())]);

    h.tab(false);
    // Focus is on r-0's ⋮ more button; one more Tab must leave the list to After
    // without visiting any control of r-1, r-2 or r-3.
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::After]);
}

/// A click on a row makes it the row in hand (without drawing a keyboard
/// outline); a right press makes it the row in hand BEFORE its menu opens; the
/// Menu key (and Shift+F10) opens the row in hand's menu.
#[test]
fn click_and_right_press_set_row_in_hand_and_menu_key_opens_menu() {
    let entries: Vector<Entry> = (0..5)
        .map(|i| {
            let mut e = Entry::opens(format!("r-{i}"), format!("Row {i}"));
            e.has_menu = true;
            e
        })
        .collect();
    let mut h = Harness::new(App::new(vec![("items", entries)]));

    // Find row-0's box, then compute row-2 and row-4 vertically below it.
    h.tab(false);
    let r0 = h.focused_in_sight();
    h.key(Named::ArrowDown);
    h.key(Named::ArrowDown);
    let r2 = h.focused_in_sight();
    h.key(Named::ArrowDown);
    h.key(Named::ArrowDown);
    let r4 = h.focused_in_sight();
    h.key(Named::Home);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);

    // Click r-2: activates r-2, makes r-2 in hand, and drops keyboard focus.
    let clicked = h.press(r2.center(), mouse::Button::Left);
    assert_eq!(clicked, [Msg::Open("r-2".into())]);
    assert!(
        h.inspect().focused.is_none(),
        "click does not grant keyboard focus"
    );
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);

    // Menu key opens r-2's menu; Escape closes it and returns focus to r-2.
    h.key(Named::ContextMenu);
    assert!(h.window.open_menu().is_some(), "Menu key opened r-2 menu");
    h.key(Named::Escape);
    assert!(h.window.open_menu().is_none());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);

    // Shift+F10 also opens r-2's menu.
    let mut shift_f10 = key_down(Named::F10);
    if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = &mut shift_f10 {
        *modifiers = Modifiers::SHIFT;
    }
    h.send(&[shift_f10]);
    assert!(h.window.open_menu().is_some(), "Shift+F10 opened r-2 menu");
    h.key(Named::Escape);
    assert!(h.window.open_menu().is_none());

    // With r-2 focused, right press on r-4: makes r-4 in hand BEFORE its menu
    // opens, and closing the menu does not jump focus back to r-2.
    h.press(r4.center(), mouse::Button::Right);
    assert!(
        h.window.open_menu().is_some(),
        "right press opened r-4 menu"
    );
    assert_eq!(
        h.app.borrow().state.reader_in_hand_for_tests().as_deref(),
        Some("r-4"),
        "r-4 is already in hand while its menu is open"
    );
    h.key(Named::Escape);
    assert!(h.window.open_menu().is_none());
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-4".into())]);
    let _ = r0;
}

/// The focus outline is on the row in hand while the list has keyboard focus
/// and ONLY ONE outline is drawn (when moving from row to its inner toggle, the
/// row's outline disappears); `shows`, `starts`, and disabled `opens` rows are
/// all stops with a single outline.
#[test]
fn only_one_focus_outline_is_drawn_and_all_row_kinds_are_stops() {
    let mut e0 = Entry::opens("r-0", "Opens row");
    e0.has_controls = true;
    e0.starred = true; // always visible so toggling does not confound edge pixels
    let mut e1 = Entry::opens("r-1", "Disabled row");
    e1.disabled = Some("Offline");
    let mut e2 = Entry::opens("r-2", "Shows row");
    e2.kind = EntryKind::Shows;
    let mut e3 = Entry::opens("r-3", "Starts row");
    e3.kind = EntryKind::Starts;

    let mut h = Harness::new(App::new(vec![(
        "items",
        Vector::from(vec![e0, e1, e2, e3]),
    )]));
    let unfocused_frame = h.drawn();

    // Tab onto r-0: r-0's left edge gains the focus outline; r-1 stays untouched.
    h.tab(false);
    let r0 = h.focused_in_sight();
    let r0_frame = h.drawn();
    let left_edge = Rectangle::new(Point::new(r0.x, r0.y), Size::new(4.0, r0.height));
    assert_ne!(
        crop(&unfocused_frame, left_edge),
        crop(&r0_frame, left_edge),
        "r-0 draws its focus outline"
    );

    // Space also activates opens rows.
    assert_eq!(h.send(&[typing(' ')]), [Msg::Open("r-0".into())]);

    // Tab to r-0's star toggle: r-0's left edge loses its outline while the
    // toggle gains its own (proving only ONE outline is drawn at a time).
    h.tab(false);
    let toggle_box = h.focused_in_sight();
    let toggle_frame = h.drawn();
    assert_eq!(
        crop(&unfocused_frame, left_edge),
        crop(&toggle_frame, left_edge),
        "r-0 outline is gone when focus moves to its toggle"
    );
    assert_ne!(
        crop(&r0_frame, toggle_box),
        crop(&toggle_frame, toggle_box),
        "toggle has the one outline"
    );

    // Down from r-0 reaches disabled r-1 (Enter and Space do nothing).
    h.key(Named::ArrowDown);
    let _ = h.focused_in_sight();
    assert_eq!(h.key(Named::Enter), []);
    assert_eq!(h.send(&[typing(' ')]), []);

    // Down reaches passive `shows` r-2 (focused with outline; Enter and Space do nothing).
    h.key(Named::ArrowDown);
    let r2 = h.focused_in_sight();
    let r2_edge = Rectangle::new(Point::new(r2.x, r2.y), Size::new(4.0, r2.height));
    assert_ne!(
        crop(&unfocused_frame, r2_edge),
        crop(&h.drawn(), r2_edge),
        "shows row draws focus outline"
    );
    assert_eq!(h.key(Named::Enter), []);
    assert_eq!(h.send(&[typing(' ')]), []);

    // Down reaches `starts` r-3 (icon+name target focused; Enter and Space start it).
    h.key(Named::ArrowDown);
    let _ = h.focused_in_sight();
    assert_eq!(h.key(Named::Enter), [Msg::Start("r-3".into())]);
    assert_eq!(h.send(&[typing(' ')]), [Msg::Start("r-3".into())]);
}

/// Keys typed in a field of a row (an inline rename `TextEntry`), including Up,
/// Down, PageUp, PageDown, Home, End, letters and Enter, belong to the field
/// and move nothing in the list.
#[test]
fn keys_in_a_rename_field_stay_in_the_field_and_move_nothing() {
    let e0 = Entry::opens("r-0", "First");
    let mut e1 = Entry::opens("r-1", "Renaming");
    e1.kind = EntryKind::Rename;
    let e2 = Entry::opens("r-2", "Third");
    let mut h = Harness::new(App::new(vec![("items", Vector::from(vec![e0, e1, e2]))]));

    h.tab(false);
    h.key(Named::ArrowDown);
    // Focus is now on r-1's TextEntry ("oak").
    h.send(&[typing('s')]);
    assert_eq!(h.app.borrow().rename_box.value(), "oaks");

    // Navigation keys that a one-line TextEntry does NOT capture must still
    // move nothing while the field has focus.
    for key in [
        Named::ArrowUp,
        Named::ArrowDown,
        Named::PageUp,
        Named::PageDown,
        Named::Home,
        Named::End,
    ] {
        h.key(key);
    }
    assert_eq!(
        h.app.borrow().state.reader_in_hand_for_tests().as_deref(),
        Some("r-1"),
        "list did not move while typing in rename field"
    );
    assert_eq!(
        h.key(Named::Enter),
        [Msg::RenameSubmit("r-1".into())],
        "Enter submitted the rename field, not another row"
    );
}

/// A list in a window behind another hears nothing (arrows, PageDown, End,
/// Enter, Menu key) and draws no focus outline.
#[test]
fn a_list_in_a_window_behind_another_hears_nothing() {
    let entries: Vector<Entry> = (0..5)
        .map(|i| {
            let mut e = Entry::opens(format!("r-{i}"), format!("Row {i}"));
            e.has_menu = true;
            e
        })
        .collect();
    let mut h = Harness::new(App::new(vec![("items", entries)]));
    let unfocused = h.drawn();
    h.tab(false);
    let r0 = h.focused_in_sight();
    let edge = Rectangle::new(Point::new(r0.x, r0.y), Size::new(4.0, r0.height));
    assert_ne!(crop(&unfocused, edge), crop(&h.drawn(), edge));

    // Window goes behind another.
    h.send(&[Event::Window(native_window::Event::Unfocused)]);
    assert_eq!(
        crop(&unfocused, edge),
        crop(&h.drawn(), edge),
        "outline hides when window goes behind"
    );
    for key in [
        Named::ArrowDown,
        Named::PageDown,
        Named::End,
        Named::Enter,
        Named::ContextMenu,
    ] {
        assert_eq!(h.key(key), [], "heard {key:?} while behind");
    }
    assert_eq!(h.window.open_menu(), None);
    assert_eq!(
        h.app.borrow().state.reader_in_hand_for_tests().as_deref(),
        Some("r-0")
    );

    // Back in front: outline returns and keys work again.
    h.send(&[Event::Window(native_window::Event::Focused)]);
    assert_ne!(crop(&unfocused, edge), crop(&h.drawn(), edge));
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);
}

/// `View::problems` reports `RowWithNoStop` for a `.one_stop()` item with no
/// focusable widget, and reports nothing for valid `ListRow` kinds. (Two
/// columns on `.one_stop()` is refused at compile time.)
#[test]
fn problems_reports_row_with_no_stop() {
    let width = ColumnWidth::between(COL_MIN, COL_MAX);
    let state = ListState::new();
    let no_stop = list(&state, Msg::List)
        .one_stop()
        .groups([Group::new(Kind::SettingsSection, "g1").items(["plain"], |s| *s, Label::new)])
        .in_one_column(width);
    let view = stages([] as [Part<'_, Msg>; 0], no_stop.into_part().named("l"));
    let mistakes: Vec<Mistake> = view
        .problems(&renderer(), ROOM)
        .into_iter()
        .map(|p| p.mistake)
        .collect();
    assert!(
        mistakes.contains(&Mistake::RowWithNoStop),
        "expected RowWithNoStop, got {mistakes:?}"
    );

    // Valid ListRow kinds (opens, disabled opens, shows, starts) have zero problems.
    let state2 = ListState::new();
    let valid = list(&state2, Msg::List)
        .one_stop()
        .groups([Group::new(Kind::SettingsSection, "g1").items(
            [0u8, 1, 2, 3],
            |i| format!("k-{i}"),
            |i| match i {
                0 => ListRow::opens("Open", Msg::Open("0".into())),
                1 => ListRow::opens("Off", Msg::Open("1".into())).disabled("Unavailable"),
                2 => ListRow::shows("Read only"),
                _ => ListRow::starts("Track", Msg::Start("3".into())),
            },
        )])
        .in_one_column(width);
    let view2 = stages([] as [Part<'_, Msg>; 0], valid.into_part().named("l"));
    assert_eq!(view2.problems(&renderer(), ROOM), []);
}

/// Deleting a row from its own menu, or while a dialog opened from it is open,
/// hands the keyboard to the replacement row once the menu or dialog closes.
#[test]
fn deleting_a_row_from_its_menu_or_dialog_hands_focus_to_its_replacement() {
    let entries: Vector<Entry> = (0..5)
        .map(|i| {
            let mut e = Entry::opens(format!("r-{i}"), format!("Row {i}"));
            e.has_delete_menu = true;
            e
        })
        .collect();
    let dialog_open = Rc::new(RefCell::new(false));
    let dialog_flag = dialog_open.clone();
    let window = Mounted::new(ROOM).covered_by(move || {
        if !*dialog_flag.borrow() {
            return None;
        }
        let btn = crate::window::fixture::blank(Id::new("dlg-ok"), 80.0, 32.0, Some(Msg::After));
        Some(crate::window_layers::Layer::dialog(
            Id::new("confirm"),
            btn,
            Id::new("dlg-ok"),
        ))
    });
    let mut h = Harness::with_window(App::new(vec![("items", entries)]), window);
    h.tab(false);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);

    // Menu key on r-1 -> Enter chooses Delete; app removes r-1 in that same
    // update before the next view/frame closes the menu and returns focus.
    h.key(Named::ContextMenu);
    assert!(h.window.open_menu().is_some());
    assert_eq!(
        h.send(&[key_down(Named::Enter)]),
        [Msg::MenuDelete("r-1".into())]
    );
    assert!(h.window.open_menu().is_none());
    // Keyboard must now be on r-2 without needing Tab.
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);

    // Open a dialog while r-2 has focus, delete r-2, close the dialog: r-3 gets focus.
    *dialog_open.borrow_mut() = true;
    h.settle(|_, _| Vec::new());
    h.app.borrow_mut().remove_key("r-2");
    *dialog_open.borrow_mut() = false;
    h.settle(|_, _| Vec::new());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-3".into())]);
}

/// `End` followed by `Enter` (or key release) in a single event batch before
/// the next view arrives never opens the old row and never undoes the step;
/// once built, the target row gets the keyboard.
#[test]
fn end_then_enter_in_one_batch_never_opens_the_old_row() {
    let mut h = LongHarness::new();
    h.tab(false);
    h.assert_in_sight("row-0");

    // End + Enter in one batch before row-4999 is built: Enter is swallowed.
    let sent = h.settle(|w, v| w.send_at_once(v, &[key_down(Named::End), key_down(Named::Enter)]));
    assert_eq!(sent, [], "Enter while End waits must not open row-0");
    h.assert_in_sight("row-4999");

    // Home + KeyReleased(Home) in one batch before row-0 is built: step holds.
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
        ..
    }) = key_down(Named::Home)
    else {
        unreachable!();
    };
    let home_up = Event::Keyboard(keyboard::Event::KeyReleased {
        key,
        modified_key,
        physical_key,
        location,
        modifiers,
    });
    let sent = h.settle(|w, v| w.send_at_once(v, &[key_down(Named::Home), home_up]));
    assert_eq!(sent, []);
    h.assert_in_sight("row-0");
}

/// The list never steals the keyboard from outside — neither when the
/// application removes the focused row and focuses an outside editor in one
/// update, nor when the user clicks an outside search box while `End` waits.
#[test]
fn list_never_steals_focus_from_an_outside_editor_or_click() {
    let editor_id = Id::new("outside-search");
    let entries: Vector<Entry> = (0..5)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Row {i}")))
        .collect();
    let mut app = App::new(vec![("items", entries)]);
    app.with_outside_editor = Some(editor_id.clone());
    let mut h = Harness::new(app);
    // Tab past outside-editor onto r-0, then Down to r-1.
    h.tab(false);
    h.tab(false);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);

    // Remove r-1 AND focus the outside editor before the next frame settles.
    h.app.borrow_mut().remove_key("r-1");
    let focus_id = editor_id.clone();
    h.settle(|w, v| {
        let mut op = cosmic::iced::advanced::widget::operation::focusable::focus::<()>(focus_id);
        w.operate(v, &mut op);
        Vec::new()
    });
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "at most one control focused");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&editor_id),
        "outside editor kept focus"
    );
    h.send(&[typing('z')]);
    assert_eq!(h.app.borrow().outside_box.value(), "z");

    // Click outside search box while End waits on an unbuilt 5,000-row target.
    let search_id = Id::new("long-search");
    let search_box = Rc::new(RefCell::new(ShortTextBox::new()));
    let search_ref = Rc::new(RefCell::new(
        Box::leak(Box::new(ShortTextBox::new())) as &'static ShortTextBox
    ));
    let state = Rc::new(RefCell::new(ListState::new()));
    let view = {
        let state = state.clone();
        let search_ref = search_ref.clone();
        let search_id = search_id.clone();
        move || -> Element<'static, Msg> {
            let groups = long_groups().iter().map(|(id, entries)| {
                Group::new(Kind::SettingsSection, *id)
                    .heading(Label::new(*id))
                    .rows(Rows::of(entries, |e| e.key.clone()), |entry| {
                        ListRow::opens(entry.title.clone(), Msg::Open(entry.key.clone()))
                            .into_part()
                    })
            });
            let width = ColumnWidth::between(COL_MIN, COL_MAX);
            let listed = list(&state.borrow(), Msg::List)
                .one_stop()
                .groups(groups)
                .in_one_column(width)
                .grows()
                .named("long-list");
            let root = column(
                Kind::GroupSeparate,
                [
                    TextEntry::new(*search_ref.borrow(), Msg::OutsideEdit)
                        .id(search_id.clone())
                        .called("Search")
                        .named("search"),
                    listed.into_part(),
                ],
            );
            stages([] as [Part<'static, Msg>; 0], root).into()
        }
    };
    let mut window = Mounted::new(ROOM);
    let settle_long = |window: &mut Mounted,
                       state: &Rc<RefCell<ListState>>,
                       search_box: &Rc<RefCell<ShortTextBox>>,
                       search_ref: &Rc<RefCell<&'static ShortTextBox>>,
                       mut sent: Vec<Msg>| {
        for _ in 0..40 {
            for m in std::mem::take(&mut sent) {
                match m {
                    Msg::List(a) => drop(state.borrow_mut().update::<Msg>(a)),
                    Msg::OutsideEdit(a) => {
                        search_box.borrow_mut().perform(a);
                        let val = search_box.borrow().value().to_owned();
                        *search_ref.borrow_mut() =
                            Box::leak(Box::new(ShortTextBox::starting_with(&val)));
                    }
                    _ => {}
                }
            }
            sent = window.frame(&view, Instant::now());
            if sent.is_empty() {
                return;
            }
        }
        panic!("did not settle");
    };
    settle_long(&mut window, &state, &search_box, &search_ref, Vec::new());
    // Locate the search box, position the pointer over it, then Tab into row-0.
    window.tab(&view, false);
    let search_bounds = window.focused(&view).expect("search box focused");
    window.point(&view, search_bounds.center());
    window.tab(&view, false);
    // Press End, then click the search box in the SAME batch before row-4999 builds.
    let batch = [
        key_down(Named::End),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];
    let sent = window.send_at_once(&view, &batch);
    settle_long(&mut window, &state, &search_box, &search_ref, sent);
    let mut probe = Inspect::default();
    window.operate(&view, &mut probe);
    assert_eq!(probe.focused_count, 1, "only search box is focused");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&search_id),
        "click in search box cancelled OnItsWay"
    );
    let sent = window.send(&view, &[typing('q')]);
    settle_long(&mut window, &state, &search_box, &search_ref, sent);
    assert_eq!(search_box.borrow().value(), "q");
}

/// `ListState::focus_in_hand` puts a row in hand by key, brings it into view,
/// and gives the keyboard to either the row or a named control in it —
/// including for a row added in the same update or not built yet.
#[test]
fn focus_in_hand_focuses_a_new_row_control_and_an_unbuilt_row() {
    let entries: Vector<Entry> = (0..4)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Row {i}")))
        .collect();
    let mut app = App::new(vec![("items", entries)]);
    app.with_beside = true;
    let mut h = Harness::new(app);
    // Focus the outside "Before" button first.
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Before]);

    // Add a new folder row with a named TextEntry and focus its control in one update.
    let rename_id = Id::new("new-folder-name");
    {
        let mut app = h.app.borrow_mut();
        let mut new_entry = Entry::opens("new-folder", "");
        new_entry.kind = EntryKind::Rename;
        new_entry.rename_id = Some(rename_id.clone());
        app.groups[0].1.push_back(new_entry);
        app.state
            .focus_in_hand("new-folder", RowFocus::Control(rename_id.clone()));
    }
    h.settle(|_, _| Vec::new());
    let probe = h.inspect();
    assert_eq!(
        probe.focused_count, 1,
        "outside button lost focus when list claimed it"
    );
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&rename_id)
    );
    h.send(&[typing('s')]);
    assert_eq!(h.app.borrow().rename_box.value(), "oaks");

    // In a 5,000-row virtualised list, focus_in_hand(Row) reaches an unbuilt row.
    let mut long = LongHarness::new();
    long.state
        .borrow_mut()
        .focus_in_hand("row-4999", RowFocus::Row);
    long.settle(|_, _| Vec::new());
    long.assert_in_sight("row-4999");
}

/// Closing an inline rename field (turning the row back into an ordinary
/// `ListRow`) hands the keyboard to the row in hand.
#[test]
fn closing_a_rename_field_hands_focus_to_the_row_in_hand() {
    let e0 = Entry::opens("r-0", "First");
    let mut e1 = Entry::opens("r-1", "Renaming");
    e1.kind = EntryKind::Rename;
    let e2 = Entry::opens("r-2", "Third");
    let mut app = App::new(vec![("items", Vector::from(vec![e0, e1, e2]))]);
    app.close_rename_on_submit = true;
    let mut h = Harness::new(app);

    h.tab(false);
    h.key(Named::ArrowDown);
    h.send(&[typing('s')]);
    assert_eq!(h.key(Named::Enter), [Msg::RenameSubmit("r-1".into())]);
    // Rename closed -> r-1 is now an ordinary ListRow and has keyboard focus.
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);
}

/// Stepping skips rows with no stop; if no row in that direction has one,
/// nothing moves and nothing is cleared.
#[test]
fn stepping_skips_rows_with_no_stop_and_keeps_focus_at_a_dead_end() {
    let e0 = Entry::opens("r-0", "First");
    let mut e1 = Entry::opens("r-1", "No stop");
    e1.kind = EntryKind::NoStop;
    let e2 = Entry::opens("r-2", "Third");
    let mut e3 = Entry::opens("r-3", "Trailing no stop");
    e3.kind = EntryKind::NoStop;
    let mut h = Harness::new(App::new(vec![(
        "items",
        Vector::from(vec![e0, e1, e2, e3]),
    )]));

    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);
    // Down skips r-1 and lands on r-2.
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);
    // Down at r-2 sees only r-3 (no stop): nothing moves, focus is not cleared.
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);
    // Up skips r-1 back to r-0.
    h.key(Named::ArrowUp);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);
}

/// Shift+Tab from a row to a heading button leaves the button focused, and
/// clicking a text field inside a heading or `in_a_page` while a row has the
/// keyboard leaves that field focused and unfocuses only the row.
#[test]
fn heading_and_page_controls_keep_focus_on_shift_tab_and_click() {
    let entries: Vector<Entry> = (0..4)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Row {i}")))
        .collect();
    let heading_entry_id = Id::new("heading-filter");
    let page_entry_id = Id::new("page-note");
    let mut app = App::new(vec![("items", entries)]);
    app.heading_entry = Some(heading_entry_id.clone());
    app.page_entry = Some(page_entry_id.clone());
    let mut h = Harness::new(app);

    // Tab order: page-entry -> heading-filter -> heading Add -> r-0.
    h.tab(false);
    let page_bounds = h.inspect().focused.expect("page entry focused").2;
    h.tab(false);
    let heading_bounds = h.inspect().focused.expect("heading entry focused").2;
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::HeadingAdd]);
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);

    // Shift+Tab from r-0 back to heading Add must leave Add focused.
    h.tab(true);
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "heading button kept sole focus");
    assert_eq!(h.key(Named::Enter), [Msg::HeadingAdd]);

    // Return to r-0, then click the heading TextEntry: it must keep focus.
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);
    h.press(heading_bounds.center(), mouse::Button::Left);
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "only heading entry is focused");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&heading_entry_id)
    );
    h.send(&[typing('h')]);
    assert_eq!(h.app.borrow().heading_box.value(), "h");

    // Return to r-0, then click the page TextEntry (`in_a_page`): it must keep focus.
    h.tab(false);
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);
    h.press(page_bounds.center(), mouse::Button::Left);
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "only page entry is focused");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&page_entry_id)
    );
    h.send(&[typing('p')]);
    assert_eq!(h.app.borrow().page_box.value(), "p");
}

/// Choosing "New folder" from a row's menu opened by keyboard lands focus in
/// the new row's rename field even though the old row still exists; calling
/// `focus_in_hand` while a dialog stays open leaves the dialog focused until
/// the dialog closes, then hands focus to the requested row.
#[test]
fn focus_in_hand_from_menu_or_dialog_lands_when_the_loan_ends() {
    let entries: Vector<Entry> = (0..4)
        .map(|i| {
            let mut e = Entry::opens(format!("r-{i}"), format!("Row {i}"));
            e.has_new_folder_menu = true;
            e
        })
        .collect();
    let rename_id = Id::new("new-folder-entry");
    let mut app = App::new(vec![("items", entries)]);
    app.new_folder_rename_id = Some(rename_id.clone());

    let dialog_open = Rc::new(RefCell::new(false));
    let dialog_flag = dialog_open.clone();
    let dlg_ok_id = Id::new("dlg-ok");
    let dlg_ok_for_layer = dlg_ok_id.clone();
    let window = Mounted::new(ROOM).covered_by(move || {
        if !*dialog_flag.borrow() {
            return None;
        }
        let btn =
            crate::window::fixture::blank(dlg_ok_for_layer.clone(), 80.0, 32.0, Some(Msg::After));
        Some(crate::window_layers::Layer::dialog(
            Id::new("stay-open"),
            btn,
            dlg_ok_for_layer.clone(),
        ))
    });
    let mut h = Harness::with_window(app, window);

    // Part 1: Keyboard-opened menu on r-1 -> "New folder" adds a rename row
    // and calls `focus_in_hand` while r-1 still exists.
    h.tab(false);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);
    h.key(Named::ContextMenu);
    assert!(h.window.open_menu().is_some());
    assert_eq!(h.send(&[key_down(Named::Enter)]), [Msg::MenuNewFolder]);
    assert!(h.window.open_menu().is_none());
    let probe = h.inspect();
    assert_eq!(
        probe.focused_count, 1,
        "only new folder rename field focused"
    );
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&rename_id),
        "focus_in_hand survived the closing menu's give-back to r-1"
    );
    h.send(&[typing('s')]);
    assert_eq!(h.app.borrow().rename_box.value(), "oaks");

    // Part 2: Dialog stays open while the app calls `focus_in_hand`: the dialog
    // keeps sole focus until it closes, then the requested row receives focus.
    h.key(Named::Escape);
    h.app.borrow_mut().state.focus_in_hand("r-1", RowFocus::Row);
    h.settle(|_, _| Vec::new());
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);

    *dialog_open.borrow_mut() = true;
    h.settle(|_, _| Vec::new());
    let dialog_frame = h.drawn();
    h.app.borrow_mut().state.focus_in_hand("r-3", RowFocus::Row);
    h.settle(|_, _| Vec::new());
    h.send(&[Event::Mouse(mouse::Event::CursorMoved {
        position: Point::ORIGIN,
    })]);
    assert!(
        h.drawn() == dialog_frame,
        "covered list draws no focus outline under an open dialog"
    );
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "dialog keeps sole focus while open");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&dlg_ok_id)
    );
    assert_eq!(h.key(Named::Enter), [Msg::After]);

    *dialog_open.borrow_mut() = false;
    h.settle(|_, _| Vec::new());
    let probe = h.inspect();
    assert_eq!(
        probe.focused_count, 1,
        "r-3 takes sole focus when dialog closes"
    );
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-3".into())]);
}

/// Returning to a list whose `ListState` outlived the widget never steals
/// focus from an outside field, unless the application explicitly called
/// `focus_in_hand` for the returning list.
#[test]
fn remounted_list_starts_elsewhere_unless_focus_in_hand_was_called() {
    let editor_id = Id::new("page-search");
    let entries: Vector<Entry> = (0..4)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Row {i}")))
        .collect();
    let mut app = App::new(vec![("items", entries)]);
    app.with_outside_editor = Some(editor_id.clone());
    let mut h = Harness::new(app);

    // Focus the outside editor once to find its bounds, then Tab into r-1.
    h.tab(false);
    let editor_bounds = h.inspect().focused.expect("editor focused").2;
    h.tab(false);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);

    // Leave the list page while keeping ListState, click the search box, then
    // bring the list back: the search box must keep focus.
    h.app.borrow_mut().show_list = false;
    h.settle(|_, _| Vec::new());
    h.press(editor_bounds.center(), mouse::Button::Left);
    assert_eq!(
        h.inspect()
            .focused
            .as_ref()
            .and_then(|(_, id, _)| id.as_ref()),
        Some(&editor_id)
    );
    h.app.borrow_mut().show_list = true;
    h.settle(|_, _| Vec::new());
    let probe = h.inspect();
    assert_eq!(probe.focused_count, 1, "only outside search box is focused");
    assert_eq!(
        probe.focused.as_ref().and_then(|(_, id, _)| id.as_ref()),
        Some(&editor_id),
        "remounted list did not steal focus"
    );
    h.send(&[typing('a')]);
    assert_eq!(h.app.borrow().outside_box.value(), "a");

    // Unmount again, then remount with an explicit `focus_in_hand`: the
    // requested row must receive focus and clear the outside search box.
    h.app.borrow_mut().show_list = false;
    h.settle(|_, _| Vec::new());
    {
        let mut app = h.app.borrow_mut();
        app.show_list = true;
        app.state.focus_in_hand("r-2", RowFocus::Row);
    }
    h.settle(|_, _| Vec::new());
    let probe = h.inspect();
    assert_eq!(
        probe.focused_count, 1,
        "only r-2 is focused after focus_in_hand"
    );
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-2".into())]);
}

/// Calling `focus_in_hand` for a key not yet in the list unfocuses the old row
/// instead of leaving it visually focused with dead arrow keys.
#[test]
fn focus_in_hand_for_missing_row_unfocuses_old_row_and_keeps_arrows_working() {
    let entries: Vector<Entry> = (0..4)
        .map(|i| Entry::opens(format!("r-{i}"), format!("Row {i}")))
        .collect();
    let mut h = Harness::new(App::new(vec![("items", entries)]));

    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);

    // Ask for a key that is not in the list yet.
    h.app
        .borrow_mut()
        .state
        .focus_in_hand("arrives-later", RowFocus::Row);
    h.settle(|_, _| Vec::new());
    let probe = h.inspect();
    assert_eq!(
        probe.focused_count, 0,
        "old row lost focus when focus_in_hand asked for a missing key"
    );

    // Tabbing back in puts the list back in hand and arrows work normally.
    h.tab(false);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-0".into())]);
    h.key(Named::ArrowDown);
    assert_eq!(h.key(Named::Enter), [Msg::Open("r-1".into())]);
}

/// Claiming focus in one `.one_stop()` list notifies a second waiting list so
/// the waiting list does not steal the keyboard when its rows return.
#[test]
fn claiming_focus_in_one_list_cancels_a_waiting_list() {
    #[derive(Clone, Debug, PartialEq)]
    enum TwoMsg {
        ListA(ListAction),
        ListB(ListAction),
        Open(String),
    }

    let state_a = Rc::new(RefCell::new(ListState::new()));
    let state_b = Rc::new(RefCell::new(ListState::new()));
    let a_hidden = Rc::new(RefCell::new(false));
    let view = {
        let state_a = state_a.clone();
        let state_b = state_b.clone();
        let a_hidden = a_hidden.clone();
        move || -> Element<'static, TwoMsg> {
            let hidden = *a_hidden.borrow();
            let width = ColumnWidth::between(COL_MIN, COL_MAX);
            let list_a = list(&state_a.borrow(), TwoMsg::ListA)
                .one_stop()
                .groups([Group::new(Kind::SettingsSection, "group-a").items_where(
                    ["a-0", "a-1", "a-2"],
                    |k| *k,
                    move |_| !hidden,
                    |k| ListRow::opens(k, TwoMsg::Open(k.to_owned())).into_part(),
                )])
                .in_one_column(width)
                .grows()
                .named("list-a");
            let list_b = list(&state_b.borrow(), TwoMsg::ListB)
                .one_stop()
                .groups([Group::new(Kind::SettingsSection, "group-b").items(
                    ["b-0", "b-1", "b-2"],
                    |k| *k,
                    |k| ListRow::opens(k, TwoMsg::Open(k.to_owned())).into_part(),
                )])
                .in_one_column(width)
                .grows()
                .named("list-b");
            let root = column(
                Kind::GroupSeparate,
                [list_a.into_part(), list_b.into_part()],
            );
            stages([] as [Part<'static, TwoMsg>; 0], root).into()
        }
    };
    let mut window = Mounted::new(ROOM);
    let settle = |window: &mut Mounted, mut sent: Vec<TwoMsg>| -> Vec<TwoMsg> {
        let mut opened = Vec::new();
        for _ in 0..30 {
            for msg in std::mem::take(&mut sent) {
                match msg {
                    TwoMsg::ListA(a) => drop(state_a.borrow_mut().update::<TwoMsg>(a)),
                    TwoMsg::ListB(b) => drop(state_b.borrow_mut().update::<TwoMsg>(b)),
                    other => opened.push(other),
                }
            }
            sent = window.frame(&view, Instant::now());
            if sent.is_empty() {
                return opened;
            }
        }
        panic!("two-list view did not settle");
    };

    settle(&mut window, Vec::new());
    // Tab into list A's a-0.
    window.tab(&view, false);
    let sent = window.key(&view, Named::Enter);
    assert_eq!(settle(&mut window, sent), [TwoMsg::Open("a-0".into())]);

    // Filter list A to empty so list A is waiting (`OnItsWay`).
    *a_hidden.borrow_mut() = true;
    settle(&mut window, Vec::new());
    let mut probe = Inspect::default();
    window.operate(&view, &mut probe);
    assert_eq!(probe.focused_count, 0);

    // Focus list B's b-1 via `focus_in_hand`.
    state_b.borrow_mut().focus_in_hand("b-1", RowFocus::Row);
    settle(&mut window, Vec::new());
    let sent = window.key(&view, Named::Enter);
    assert_eq!(settle(&mut window, sent), [TwoMsg::Open("b-1".into())]);

    // Refill list A: it must NOT steal focus from list B's b-1.
    *a_hidden.borrow_mut() = false;
    settle(&mut window, Vec::new());
    let mut probe = Inspect::default();
    window.operate(&view, &mut probe);
    assert_eq!(probe.focused_count, 1, "only b-1 remains focused");
    let sent = window.key(&view, Named::Enter);
    assert_eq!(settle(&mut window, sent), [TwoMsg::Open("b-1".into())]);
}

/// `ListRow::shows` and `ListRow::starts` inside a `List` produce ONE
/// `Role::ListItem` node per row (never nested), with label, selected state,
/// and `position_in_set`, inside the list's `Role::ListBox` with `size_of_set`.
#[cfg(feature = "a11y")]
#[test]
fn passive_list_rows_emit_one_list_item_node_with_place_and_words() {
    use cosmic::iced::advanced::layout::Limits;
    use cosmic::iced::advanced::widget::Tree as WidgetTree;
    use iced_accessibility::accesskit::{Node, NodeId, Role};

    let state = ListState::new();
    let width = ColumnWidth::between(COL_MIN, COL_MAX);
    let listed = list(&state, Msg::List)
        .one_stop()
        .groups([Group::new(Kind::SettingsSection, "g").items(
            [0usize, 1, 2],
            |i| format!("r-{i}"),
            |i| match i {
                0 => ListRow::shows("Alpha").selected(true),
                1 => ListRow::starts("Beta", Msg::Start("r-1".into())),
                _ => ListRow::opens("Gamma", Msg::Open("r-2".into())),
            },
        )])
        .in_one_column(width);
    let mut element: Element<'_, Msg> = stages([] as [Part<'_, Msg>; 0], listed.into_part()).into();
    let _window = crate::window::Context::default().enter();
    let mut tree = WidgetTree::new(element.as_widget());
    tree.diff(element.as_widget_mut());
    let node =
        element
            .as_widget_mut()
            .layout(&mut tree, &renderer(), &Limits::new(Size::ZERO, ROOM));
    let told: Vec<(NodeId, Node)> = element
        .as_widget()
        .a11y_nodes(
            cosmic::iced::advanced::Layout::new(&node),
            &tree,
            mouse::Cursor::Unavailable,
        )
        .into();

    let boxes: Vec<_> = told
        .iter()
        .filter(|(_, n)| n.role() == Role::ListBox)
        .collect();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].1.size_of_set(), Some(3));

    let items: Vec<_> = told
        .iter()
        .filter(|(_, n)| n.role() == Role::ListItem)
        .collect();
    assert_eq!(
        items.len(),
        3,
        "exactly one Role::ListItem per row (no nested ListItem): {items:#?}"
    );
    let alpha = items
        .iter()
        .find(|(_, n)| n.position_in_set() == Some(0))
        .expect("position 0");
    assert_eq!(alpha.1.label(), Some("Alpha"));
    assert_eq!(alpha.1.is_selected(), Some(true));
    let beta = items
        .iter()
        .find(|(_, n)| n.position_in_set() == Some(1))
        .expect("position 1");
    assert_eq!(beta.1.label(), Some("Beta"));

    // Focus moves across rows (`shows`, `starts`, `opens`) and at each step
    // the focused widget id (which iced's AccessKit bridge reports as the tree
    // focus) matches an actual node in `a11y_nodes` with that row's label.
    let mut step_tab: Box<dyn Operation> =
        Box::new(cosmic::iced::advanced::widget::operation::focusable::focus_next::<()>());
    loop {
        element.as_widget_mut().operate(
            &mut tree,
            cosmic::iced::advanced::Layout::new(&node),
            &renderer(),
            &mut *step_tab,
        );
        match step_tab.finish() {
            cosmic::iced::advanced::widget::operation::Outcome::Chain(next) => step_tab = next,
            _ => break,
        }
    }
    let check_focused_a11y = |element: &mut Element<'_, Msg>,
                              tree: &mut WidgetTree,
                              node: &cosmic::iced::advanced::layout::Node,
                              expected_label: &str| {
        let mut probe = crate::focus::FocusProbe::default();
        element.as_widget_mut().operate(
            tree,
            cosmic::iced::advanced::Layout::new(node),
            &renderer(),
            &mut probe,
        );
        let focused_id = probe
            .focused
            .expect("focused row exposes a widget id for assistive technology");
        let focused_node_id = NodeId::from(iced_accessibility::A11yId::from(focused_id));
        let a11y: Vec<(NodeId, Node)> = element
            .as_widget()
            .a11y_nodes(
                cosmic::iced::advanced::Layout::new(node),
                tree,
                mouse::Cursor::Unavailable,
            )
            .into();
        let (_, a11y_node) = a11y
            .iter()
            .find(|(id, _)| *id == focused_node_id)
            .unwrap_or_else(|| panic!("focused id {focused_node_id:?} not found in a11y tree"));
        assert_eq!(a11y_node.label(), Some(expected_label));
    };
    check_focused_a11y(&mut element, &mut tree, &node, "Alpha");
    for expected in ["Beta", "Gamma"] {
        let mut sent = Vec::new();
        let mut shell = cosmic::iced::advanced::Shell::new(&mut sent);
        element.as_widget_mut().update(
            &mut tree,
            &key_down(Named::ArrowDown),
            cosmic::iced::advanced::Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer(),
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut shell,
            &Rectangle::with_size(ROOM),
        );
        check_focused_a11y(&mut element, &mut tree, &node, expected);
    }
}

/// Renders light and dark pictures of a `.one_stop()` list with the row in hand
/// in the middle (focused from keyboard, revealing its hover-only toggle).
/// Writes `list-one-stop-{light,dark}.ppm` into `HOUSEHOLD_EVIDENCE_DIR`.
#[test]
#[ignore = "evidence render"]
fn render_list_one_stop_evidence() {
    let dir = std::path::PathBuf::from(
        std::env::var("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR"),
    );
    let size = Size::new(360.0, 368.0);
    for (name, theme) in [
        ("light", cosmic::Theme::light()),
        ("dark", cosmic::Theme::dark()),
    ] {
        let state = Rc::new(RefCell::new(ListState::new()));
        let make_view = {
            let state = state.clone();
            move || -> Element<'static, Msg> {
                let machines = [
                    ("m-0", "birch", "10.0.0.11", true, true, None),
                    ("m-1", "cedar", "10.0.0.12", false, false, None),
                    ("m-2", "elm", "10.0.0.13", false, false, None),
                ];
                let backups = [
                    ("m-3", "larch", "10.0.0.14", false, false, None),
                    ("m-4", "rowan", "10.0.0.15", false, false, Some("Offline")),
                ];
                let build_row = |(key, title, addr, starred, selected, disabled): (
                    &'static str,
                    &'static str,
                    &'static str,
                    bool,
                    bool,
                    Option<&'static str>,
                )| {
                    let mut r = ListRow::opens(title, Msg::Open(key.into()))
                        .icon(Icon::silent(icon::from_name("computer-symbolic")))
                        .detail(addr)
                        .detail_under()
                        .toggle(RowToggle::new(
                            icon::from_name("starred-symbolic"),
                            "Favourite",
                            starred,
                            ["Add to favourites", "Remove from favourites"],
                            Msg::Star(key.into()),
                        ))
                        .button(RowAction::new(
                            icon::from_name("utilities-terminal-symbolic"),
                            "Open terminal",
                            Msg::Action(key.into()),
                        ))
                        .more()
                        .selected(selected);
                    if let Some(reason) = disabled {
                        r = r.disabled(reason);
                    }
                    r
                };
                let g1 = Group::new(Kind::SettingsSection, "Machines")
                    .heading(Label::new("Machines"))
                    .items(machines, |m| m.0, build_row);
                let g2 = Group::new(Kind::SettingsSection, "Backup")
                    .heading(Label::new("Backup"))
                    .items(backups, |m| m.0, build_row);
                let width = ColumnWidth::between(COL_MIN, COL_MAX);
                let listed = list(&state.borrow(), Msg::List)
                    .one_stop()
                    .groups([g1, g2])
                    .in_one_column(width)
                    .grows()
                    .named("machines");
                let page = frame(Kind::Page, listed).grows();
                stages([] as [Part<'static, Msg>; 0], page).into()
            }
        };
        let mut window = Mounted::new(size).under(theme);
        window.frame(&make_view, Instant::now());
        window.tab(&make_view, false);
        window.key(&make_view, Named::ArrowDown);
        window.key(&make_view, Named::ArrowDown);
        for _ in 0..3 {
            let msgs = window.frame(&make_view, Instant::now());
            for m in msgs {
                if let Msg::List(action) = m {
                    drop(state.borrow_mut().update::<Msg>(action));
                }
            }
        }
        let pixels = window.drawn(&make_view);
        let mut ppm =
            format!("P6\n{} {}\n255\n", size.width as u32, size.height as u32).into_bytes();
        for px in pixels.as_chunks::<4>().0 {
            ppm.extend_from_slice(&px[..3]);
        }
        std::fs::write(dir.join(format!("list-one-stop-{name}.ppm")), ppm)
            .expect("write list-one-stop evidence");
    }
}
