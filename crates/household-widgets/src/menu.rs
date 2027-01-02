// SPDX-License-Identifier: GPL-3.0-only

//! Resolved household menus (rules 17, 21c, 27–32).
//! Application actions, bindings and icon tables are resolved by the caller.

use cosmic::iced::Length;
use cosmic::iced::keyboard::Key;
use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use cosmic::widget::{self, icon};
use cosmic::{Element, theme};

use crate::problem::Mistake;
use crate::reason::Reason;
use crate::spacing::{Kind, SPACE_L};
use crate::text_menu::TextMenuWords;
use crate::text_style::TextStyle;
use household_tones::Meaning;

/// The room a menu row's width estimate ([`Menu::width`]) leaves at each
/// side of its content, beyond the icon and mark columns. The row itself
/// takes only its side inset ([`Kind::MenuRow`]: `SPACE_XXS`); the estimate
/// adds one more of the row's gaps (also `SPACE_XXS`) as slack. Together:
/// 16 px, as much as `SPACE_S`.
/// The slack is the estimate's own and promises nothing of a card: a card
/// has a frame, and may have a scrollbar's column, that the estimate does
/// not know.
fn side_room() -> f32 {
    Kind::MenuRow.inset().left + Kind::MenuRow.gap()
}
pub const MENU_MIN_WIDTH: u16 = 240;

/// The styles of a menu's words, the design's for a menu: a row's label,
/// its shortcut and whatever words trail it, and a destructive row's label
/// (which differs by its colour alone)
pub(crate) const LABEL: TextStyle = TextStyle::Interface;
/// A chosen row's label and the title of an open branch
pub(crate) const CHOSEN: TextStyle = TextStyle::InterfaceEmphasised;
/// "Show more", the row that reveals the rest of a menu: a Tertiary action,
/// underlined
pub(crate) const MORE: TextStyle = TextStyle::InterfaceEmphasised;
/// A row's second line
pub(crate) const DETAIL: TextStyle = TextStyle::Caption;

/// The style of a row's label, for both drawings of a menu and for the
/// measuring of both: emphasised where the row is chosen
/// ([`MenuItem::is_chosen`]) or is the title of an open branch, and the
/// label's style otherwise. ("Show more" is not a row's label: it is
/// [`MORE`], underlined.)
pub(crate) fn label_style(emphasised: bool) -> TextStyle {
    if emphasised { CHOSEN } else { LABEL }
}

/// The colours of a row's words, for both drawings of a menu (the list
/// libcosmic's popup draws and the menu in a window of its own): each is a
/// class a text of the row is given, read from the theme when it is drawn.
pub(crate) struct RowColours {
    /// The label's
    pub label: theme::Text,
    /// The shortcut's
    pub shortcut: theme::Text,
    /// The icon's and the mark's: the label's colour, as a class for a
    /// drawing and not for words
    pub icon: theme::Svg,
}

impl RowColours {
    /// The class the row's icon `handle` is drawn with: the label's colour
    /// for a symbolic icon, and its own colours for any other
    pub fn of_icon(&self, handle: &icon::Handle) -> theme::Svg {
        if handle.symbolic {
            self.icon.clone()
        } else {
            theme::Svg::Default
        }
    }
}

/// The one rule for the colours of a row: of its words, and of its icon and
/// its mark, which are drawn whole in its label's colour (the library's
/// Menu row: "a row's icons and marks are drawn whole in the label's
/// colour").
///
/// A row that can be chosen draws its label in the colour its surface gives
/// text, or, when it is destructive, in the tone of a failure on that surface
/// (`meaning.rs`; the design's `destructive/text`: the colour of destructive
/// words with no fill behind them, which is not the fill of a destructive
/// button). Its
/// shortcut is muted: the grey the household's tones name for body text
/// ([`household_tones::FixedRole::Dark`], the design's `grey/text-body`), the one
/// interface text not in the darkest tone (9 December 2026, to match the
/// stock COSMIC menu).
///
/// A row that cannot be chosen is greyed as a whole by its surface, so
/// nothing in it has a colour of its own: its shortcut, its icon and its
/// mark are its label's colour, and a destructive row is as grey as any
/// other.
///
/// The label's colour is for a symbolic icon, a shape with no colour of
/// its own; an icon that has colours (an application's own) keeps them
/// ([`RowColours::of_icon`]), as the dropdown's face leaves it.
///
/// Which of the three a row is, is the item's to say ([`MenuItem::tone`]);
/// where it stands in its menu is another fact
/// ([`MenuItem::goes_to_the_tail`]).
pub(crate) fn row_colours(tone: RowTone) -> RowColours {
    let muted = theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
        color: Some(crate::look::dark_grey(theme)),
        ..Default::default()
    });
    match tone {
        RowTone::Plain => RowColours {
            label: theme::Text::Default,
            shortcut: muted,
            icon: theme::Svg::Default,
        },
        RowTone::Destructive => RowColours {
            label: theme::Text::Custom(|theme| cosmic::iced::widget::text::Style {
                color: Some(destructive(theme).text),
                ..Default::default()
            }),
            shortcut: muted,
            icon: theme::Svg::custom(|theme| cosmic::iced::widget::svg::Style {
                color: Some(destructive(theme).icon),
            }),
        },
        RowTone::Greyed => RowColours {
            label: theme::Text::Default,
            shortcut: theme::Text::Default,
            icon: theme::Svg::Default,
        },
    }
}

/// The tones of a destructive row, on a menu's surface
fn destructive(theme: &cosmic::Theme) -> crate::meaning::Tones {
    let menu = crate::surface::filled(household_tones::Surface::Popup, theme);
    crate::meaning::tones(Meaning::Failure, menu.fill, theme)
}

/// What a row of a menu is drawn as. It is one of three and not two answers
/// (can it be chosen, is it destructive), since a row that cannot be chosen
/// is grey whatever it would do. [`MenuItem::tone`] says which, and its
/// colours are [`row_colours`]'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTone {
    /// In the colours its surface gives words
    Plain,
    /// Its label, its symbolic icon and its mark in the destructive text
    /// colour
    Destructive,
    /// Greyed as a whole by its surface: it cannot be chosen
    Greyed,
}

/// A check box or one choice among radio options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMark {
    Check(bool),
    Radio(bool),
}

/// An item whose application-specific metadata has already been resolved.
#[derive(Clone)]
pub struct MenuItem<M> {
    pub label: String,
    pub message: M,
    pub icon: Option<icon::Handle>,
    pub shortcut: Option<KeyBind>,
    pub mark: Option<MenuMark>,
    /// Why the row cannot be chosen, where it cannot. Any text greys the row,
    /// also one with nothing in it ([`Reason`]), and `None` alone does not. It is
    /// said with [`disabled`](Self::disabled).
    pub disabled_reason: Option<String>,
    pub destructive: bool,
    /// A second line under the label, in the caption style: what the row
    /// acts on, such as the folder an "Open in …" row opens. In a window's
    /// menu it is measured into the menu's width and height, wraps rather
    /// than clips, and the row's selected, hovered and disabled states
    /// cover it with the label. In a text box's own menu
    /// ([`crate::text_menu`]) it is measured into the width only: that
    /// menu's rows are libcosmic's, 36 high, and two lines do not fit in
    /// one. Give no second line to a row of that menu.
    pub detail: Option<String>,
    /// Whole text written to the clipboard when this row is activated (for
    /// example a `CommandBox`'s context-menu Copy action).
    pub copy: Option<String>,
}

impl<M> MenuItem<M> {
    /// A plain row: no icon, shortcut, mark, detail or disabled reason.
    pub fn new(label: impl Into<String>, message: M) -> Self {
        Self {
            label: label.into(),
            message,
            icon: None,
            shortcut: None,
            mark: None,
            disabled_reason: None,
            destructive: false,
            detail: None,
            copy: None,
        }
    }
    /// A row for something that is on or off, with a check while it is `on`. To
    /// choose it sends what `message` makes of the value it is to have, so nobody
    /// writes the opposite of what is, as with a
    /// [`Switch`](crate::view::Switch).
    ///
    /// ```
    /// use household_widgets::view::{Menu, MenuItem};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     Grid(bool),
    ///     Paste,
    /// }
    ///
    /// fn of_the_page(has_grid: bool, nothing_copied: bool) -> Menu<Message> {
    ///     let nothing = nothing_copied.then_some("Nothing is copied");
    ///     Menu::new()
    ///         .item(MenuItem::toggle("Show grid", has_grid, Message::Grid))
    ///         .item(MenuItem::new("Paste", Message::Paste).disabled(nothing))
    /// }
    /// ```
    pub fn toggle(label: impl Into<String>, on: bool, message: impl Fn(bool) -> M) -> Self {
        Self {
            mark: Some(MenuMark::Check(on)),
            ..Self::new(label, message(!on))
        }
    }
    /// It cannot be chosen now, for `reason`, which it says to a person who comes
    /// to it: a text, or an `Option` of one, where `None` leaves the row as it
    /// was ([`Reason`]).
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.disabled_reason = reason.into().into();
        self
    }
    /// Why the row cannot be chosen, or that nothing is in the way
    pub(crate) fn reason(&self) -> Reason {
        Reason::from(self.disabled_reason.as_deref())
    }
    /// Whether the row is the chosen one of its options: the radio mark
    /// that is on. A row that is chosen and cannot be picked is still
    /// chosen: it says which option holds, and its fade says that it
    /// cannot be picked. Every place that asks whether a row is chosen
    /// asks this.
    pub fn is_chosen(&self) -> bool {
        matches!(self.mark, Some(MenuMark::Radio(true)))
    }
    /// What the row is drawn as. A row that is said to be destructive and
    /// can be chosen is drawn destructive, with a mark as without one; one
    /// that cannot be chosen is grey as any other. Both drawings of a menu
    /// ask this.
    pub fn tone(&self) -> RowTone {
        if self.disabled_reason.is_some() {
            RowTone::Greyed
        } else if self.destructive {
            RowTone::Destructive
        } else {
            RowTone::Plain
        }
    }
    /// Whether the row goes to the last group of its menu, which is for
    /// destructive actions. A row with a mark is a choice and not an
    /// action: it stays in its group, among the choices it is one of,
    /// since taking it out would change what the group says. The ordering
    /// of a menu and its outline ask this.
    pub fn goes_to_the_tail(&self) -> bool {
        self.destructive && self.mark.is_none()
    }
    /// The same row with a caption line under its label.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    /// The same row with `icon` in its icon column.
    pub fn icon(mut self, icon: impl Into<icon::Handle>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    /// Marks this row as destructive: drawn in the failure tone and placed in
    /// the tail group, set apart by a divider (M3).
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    /// Writes `text` to the clipboard when this row activates, before
    /// publishing its message.
    pub(crate) fn copies(mut self, text: impl Into<String>) -> Self {
        self.copy = Some(text.into());
        self
    }
}

/// One row of a [`Menu`].
#[derive(Clone)]
pub enum Row<M> {
    Item(MenuItem<M>),
    Divider,
    /// A submenu: a row that opens another card beside this one, or inline.
    Folder(String, Menu<M>),
    /// "Show the rest": a disclosure of more rows of this same menu.
    ///
    /// The label is a Tertiary action (rule 7: accent text, underlined,
    /// emphasised, no wash) in the menu's own list. Activating it (click, Enter or Space)
    /// keeps the menu open, removes this row and shows the rows of the inner
    /// menu in its place, in the same group of the same card: no frame, no
    /// submenu. Keyboard focus lands on the first revealed row. Nothing is
    /// shown again once expanded in the same session; the state is the window
    /// chain's disclosure state ([`ChainRequest::expand`](crate::window::ChainRequest::expand)),
    /// gone when the menu closes, so the menu opens collapsed every time.
    ///
    /// The rows a More reveals belong to this menu, as if they had been
    /// written at its position: they take part in its marks, icon column,
    /// dividers and destructive-last order, and the menu is as wide as its
    /// widest revealed row from the start, so expanding changes the card's
    /// height and never its width (rule 8b). A More inside the revealed rows
    /// is a second disclosure.
    ///
    /// Built by [`Menu::more`]. For the expansion state to reach the menu, the
    /// surface needs `MenuSurface::disclosures`;
    /// without it the rows are simply shown.
    More(String, Menu<M>),
}

#[derive(Clone)]
pub struct Menu<M> {
    rows: Vec<Row<M>>,
}

/// What an application gives a menu to be drawn with: the function that
/// finds one of its bundled marks by name (the check, the two radio
/// glyphs, the arrows of a branch). It is all an application gives: a
/// row's words are in the styles of the type scale ([`TextStyle`]).
pub type FindIcon = fn(&'static str) -> icon::Handle;

impl<M> Default for Menu<M> {
    fn default() -> Self {
        Self { rows: Vec::new() }
    }
}

impl<M> Menu<M> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn item(mut self, item: MenuItem<M>) -> Self {
        self.rows.push(Row::Item(item));
        self
    }
    pub fn divider(mut self) -> Self {
        self.rows.push(Row::Divider);
        self
    }
    pub fn folder(mut self, label: impl Into<String>, menu: Self) -> Self {
        self.rows.push(Row::Folder(label.into(), menu));
        self
    }
    /// A "show the rest" row with `label`, revealing `rest` in place of itself
    /// when activated; see [`Row::More`].
    ///
    /// ```ignore
    /// // the newest model of each family, and a tertiary row for the others
    /// Menu::new()
    ///     .item(MenuItem::new("Opus 5.5", Pick(Opus55)))
    ///     .item(MenuItem::new("Sonnet 5.5", Pick(Sonnet55)))
    ///     .more("Show older models", Menu::new()
    ///         .item(MenuItem::new("Opus 5.1", Pick(Opus51))))
    /// ```
    pub fn more(mut self, label: impl Into<String>, rest: Self) -> Self {
        self.rows.push(Row::More(label.into(), rest));
        self
    }
    /// The row as written, for the surface to rebuild a level.
    pub(crate) fn push(mut self, row: Row<M>) -> Self {
        self.rows.push(row);
        self
    }
    pub fn append(mut self, other: Self) -> Self {
        if !other.is_empty() {
            self.rows.push(Row::Divider);
            self.rows.extend(other.rows);
        }
        self
    }
    /// This menu where something is selected to be read: it copies those `words`. A row
    /// that copies all of what the menu is for copies them in place of that; else the
    /// menu begins with *Copy*, which sends `closes`
    pub(crate) fn copies(mut self, words: &str, closes: M, find_icon: FindIcon) -> Self {
        let mut all = self.rows.iter_mut().filter_map(|row| match row {
            Row::Item(item) => item.copy.as_mut(),
            Row::Divider | Row::Folder(..) | Row::More(..) => None,
        });
        if let Some(all) = all.next() {
            words.clone_into(all);
            return self;
        }
        let mut copy = MenuItem::new(TextMenuWords::default().copy, closes)
            .icon(find_icon("edit-copy-symbolic"))
            .copies(words);
        copy.shortcut = Some(KeyBind {
            modifiers: vec![Modifier::Ctrl],
            key: Key::Character("c".into()),
        });
        Self::new().item(copy).append(self)
    }
    pub fn is_empty(&self) -> bool {
        !self.rows.iter().any(|r| !matches!(r, Row::Divider))
    }
    pub fn rows(&self) -> &[Row<M>] {
        &self.rows
    }
    /// What is wrong with its rows, and with those of the menus in it
    /// ([`Mistake`]): one for each row
    pub(crate) fn mistakes(&self) -> Vec<Mistake> {
        let of_a_row = |row: &Row<M>| match row {
            Row::Item(item) => item.reason().mistake().into_iter().collect(),
            Row::Folder(_, menu) | Row::More(_, menu) => menu.mistakes(),
            Row::Divider => Vec::new(),
        };
        self.rows.iter().flat_map(of_a_row).collect()
    }
    pub fn map<N>(self, f: impl Fn(M) -> N) -> Menu<N> {
        fn go<M, N>(menu: Menu<M>, f: &impl Fn(M) -> N) -> Menu<N> {
            Menu {
                rows: menu
                    .rows
                    .into_iter()
                    .map(|row| match row {
                        Row::Item(i) => Row::Item(MenuItem {
                            label: i.label,
                            message: f(i.message),
                            icon: i.icon,
                            shortcut: i.shortcut,
                            mark: i.mark,
                            disabled_reason: i.disabled_reason,
                            destructive: i.destructive,
                            detail: i.detail,
                            copy: i.copy,
                        }),
                        Row::Divider => Row::Divider,
                        Row::Folder(label, menu) => Row::Folder(label, go(menu, f)),
                        Row::More(label, menu) => Row::More(label, go(menu, f)),
                    })
                    .collect(),
            }
        }
        go(self, &f)
    }
    /// The rows in display order, useful for inspecting a resolved menu.
    pub fn outline(&self) -> Vec<String> {
        fn add<M>(rows: &[Row<M>], indent: &str, lines: &mut Vec<String>) {
            let marks = has_marks(rows);
            for at in ordered(rows) {
                match at.and_then(|i| rows.get(i)) {
                    Some(Row::Item(item)) => {
                        let mut line = format!("{indent}{}", item.label);
                        if marks {
                            line = format!(
                                "{indent}[{}] {}",
                                if matches!(
                                    item.mark,
                                    Some(MenuMark::Check(true) | MenuMark::Radio(true))
                                ) {
                                    "x"
                                } else {
                                    " "
                                },
                                item.label
                            );
                        }
                        if let Some(key) = &item.shortcut {
                            line.push_str(&format!("\t{key}"));
                        }
                        if let Some(reason) = &item.disabled_reason {
                            line.push_str(&format!("\tgreyed: {reason}"));
                        }
                        if item.goes_to_the_tail() {
                            line.push_str("\tdestructive");
                        }
                        lines.push(line);
                        if let Some(detail) = &item.detail {
                            lines.push(format!("{indent}    {detail}"));
                        }
                    }
                    Some(Row::Folder(label, menu)) => {
                        lines.push(format!("{indent}{label} ▸"));
                        add(&menu.rows, &format!("{indent}  "), lines);
                    }
                    Some(Row::More(label, menu)) => {
                        lines.push(format!("{indent}{label} …"));
                        add(&menu.rows, &format!("{indent}  "), lines);
                    }
                    Some(Row::Divider) | None => lines.push(format!("{indent}—")),
                }
            }
        }
        let mut lines = Vec::new();
        add(&self.rows, "", &mut lines);
        lines
    }
    /// An estimate of the width this menu and all its submenus need, made
    /// from the words alone, before anything is laid out: no narrower than
    /// [`MENU_MIN_WIDTH`]. It is the width of a right-click menu and of a
    /// button's ([`MenuPlace`](crate::window::MenuPlace)), and it
    /// is for what must have a width before the rows exist: the text box's
    /// menu, which is still the toolkit's pop-up ([`crate::text_menu()`]), and
    /// an application that wants several menus one width. The card of any
    /// other menu is as wide as its rows are measured to need
    /// ([`crate::menu_surface`], `measured`).
    pub fn width(&self) -> u16 {
        width(&self.rows).ceil() as u16
    }
}

pub(crate) fn ordered<M>(rows: &[Row<M>]) -> Vec<Option<usize>> {
    let destructive = |r: &Row<M>| matches!(r, Row::Item(i) if i.goes_to_the_tail());
    let positions = |last: bool| {
        rows.iter()
            .enumerate()
            .filter(move |(_, row)| destructive(row) == last)
            .map(|(position, _)| position)
    };
    let rest = positions(false);
    let last: Vec<_> = positions(true).collect();
    let tail = (!last.is_empty())
        .then_some(None)
        .into_iter()
        .chain(last.into_iter().map(Some));
    let mut result = Vec::new();
    for at in rest.map(Some).chain(tail) {
        if at.is_none_or(|i| matches!(rows.get(i), Some(Row::Divider) | None)) {
            if matches!(result.last(), Some(Some(_))) {
                result.push(None);
            }
        } else {
            result.push(at);
        }
    }
    if result.last() == Some(&None) {
        result.pop();
    }
    result
}

fn has_marks<M>(rows: &[Row<M>]) -> bool {
    rows.iter()
        .any(|r| matches!(r, Row::Item(i) if i.mark.is_some()))
}

/// The rows of a menu with every [`Row::More`] replaced, recursively, by the
/// rows it reveals, and the labels of those disclosure rows.
fn revealed<M>(rows: &[Row<M>]) -> (Vec<&Row<M>>, Vec<&str>) {
    let (mut shown, mut labels) = (Vec::new(), Vec::new());
    for row in rows {
        if let Row::More(label, rest) = row {
            let (inner, inner_labels) = revealed(&rest.rows);
            shown.extend(inner);
            labels.push(label.as_str());
            labels.extend(inner_labels);
        } else {
            shown.push(row);
        }
    }
    (shown, labels)
}

/// `rows` with every disclosure expanded: what a menu without disclosure
/// state shows.
fn flattened<M>(rows: Vec<Row<M>>) -> Vec<Row<M>> {
    rows.into_iter()
        .flat_map(|row| match row {
            Row::More(_, rest) => flattened(rest.rows),
            other => vec![other],
        })
        .collect()
}

/// Resolved visual data for one household menu row.
#[derive(Clone)]
pub struct MenuRow {
    pub reserve_mark: bool,
    pub mark: Option<icon::Handle>,
    pub icon: Option<icon::Handle>,
    pub label: String,
    pub shortcut: String,
    /// What the row is drawn as: an item's own is [`MenuItem::tone`]
    pub tone: RowTone,
    pub selected: bool,
    pub folder: bool,
    /// The caption line under the label
    pub detail: Option<String>,
}

impl MenuRow {
    /// The style of the row's label: a chosen row's is emphasised
    fn label_style(&self) -> TextStyle {
        label_style(self.selected)
    }

    pub fn label_indent(reserve_mark: bool) -> f32 {
        let space = Kind::MenuRow.gap();
        f32::from(LABEL.letter_sized())
            + space
            + if reserve_mark {
                f32::from(LABEL.letter_sized()) + space
            } else {
                0.0
            }
    }

    pub fn width(&self) -> f32 {
        let label = self.label_style().width_of(&self.label);
        let label = label.max(
            self.detail
                .as_deref()
                .map_or(0.0, |detail| DETAIL.width_of(detail)),
        );
        let trailing = if self.folder {
            f32::from(LABEL.letter_sized())
        } else {
            LABEL.width_of(&self.shortcut)
        };
        2.0 * side_room()
            + Self::label_indent(self.reserve_mark)
            + label
            + if self.folder || !self.shortcut.is_empty() {
                SPACE_L + trailing
            } else {
                0.0
            }
    }
}

/// The width a level of rows needs, with every disclosure counted as
/// expanded: the revealed rows are measured as members of this level (its mark
/// and icon columns reserve space for them), and the disclosure rows' own
/// labels too, so expanding one never widens the card.
fn width<M>(rows: &[Row<M>]) -> f32 {
    let (shown, labels) = revealed(rows);
    let marks = shown
        .iter()
        .any(|r| matches!(r, Row::Item(i) if i.mark.is_some()));
    let more = labels
        .into_iter()
        .map(|label| 2.0 * side_room() + MenuRow::label_indent(marks) + MORE.width_of(label));
    let rows = shown.into_iter().map(|r| match r {
        Row::Item(i) => MenuRow {
            reserve_mark: marks,
            mark: None,
            icon: None,
            label: i.label.clone(),
            shortcut: i
                .shortcut
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            tone: i.tone(),
            selected: i.is_chosen(),
            folder: false,
            detail: i.detail.clone(),
        }
        .width(),
        Row::Folder(label, menu) => MenuRow {
            reserve_mark: marks,
            mark: None,
            icon: None,
            label: label.clone(),
            shortcut: String::new(),
            tone: RowTone::Plain,
            selected: false,
            folder: true,
            detail: None,
        }
        .width()
        .max(width(&menu.rows)),
        Row::Divider | Row::More(_, _) => 0.0,
    });
    rows.chain(more).fold(f32::from(MENU_MIN_WIDTH), f32::max)
}

impl<M: Clone + 'static> Menu<M> {
    /// The menu as libcosmic's own menu rows. Only a text box's menu
    /// ([`crate::text_menu`]) opens as libcosmic's popup; every other menu
    /// is a window's chain ([`crate::window`]).
    pub(crate) fn trees(self, find_icon: FindIcon) -> Vec<widget::menu::Tree<M>> {
        // libcosmic's tree has no disclosure state: a text box's menu shows
        // every row
        let all = flattened(self.rows);
        let marks = has_marks(&all);
        let order = ordered(&all);
        let mut rows: Vec<_> = all.into_iter().map(Some).collect();
        order
            .into_iter()
            .map(
                |at| match at.and_then(|i| rows.get_mut(i).and_then(Option::take)) {
                    Some(Row::Item(item)) => draw(item, marks, find_icon),
                    Some(Row::Folder(label, menu)) => {
                        let children = menu.trees(find_icon);
                        let row = MenuRow {
                            reserve_mark: marks,
                            mark: None,
                            icon: None,
                            label,
                            shortcut: String::new(),
                            tone: RowTone::Plain,
                            selected: false,
                            folder: true,
                            detail: None,
                        }
                        .contents(find_icon);
                        let button = widget::menu::menu_button(row).class(crate::button::unringed(
                            if children.is_empty() {
                                theme::Button::MenuItem
                            } else {
                                theme::Button::MenuFolder
                            },
                        ));
                        widget::menu::Tree::with_children(
                            widget::RcElementWrapper::new(Element::from(button)),
                            children,
                        )
                    }
                    Some(Row::Divider | Row::More(_, _)) | None => widget::menu::Tree::from(
                        Element::from(widget::divider::horizontal::light()),
                    ),
                },
            )
            .collect()
    }
}

fn draw<M: Clone + 'static>(
    item: MenuItem<M>,
    marks: bool,
    find_icon: FindIcon,
) -> widget::menu::Tree<M> {
    widget::menu::Tree::from(item_element(item, marks, find_icon))
}

pub(crate) fn item_element<M: Clone + 'static>(
    item: MenuItem<M>,
    marks: bool,
    find_icon: FindIcon,
) -> Element<'static, M> {
    let chosen = item.is_chosen();
    let tone = item.tone();
    let reason = item.reason();
    let mark = match item.mark {
        Some(MenuMark::Check(true)) => Some("object-select-symbolic"),
        Some(MenuMark::Radio(true)) => Some("radio-chosen-symbolic"),
        Some(MenuMark::Radio(false)) => Some("radio-empty-symbolic"),
        _ => None,
    };
    let row = MenuRow {
        reserve_mark: marks,
        mark: mark.map(find_icon),
        icon: item.icon,
        label: item.label,
        shortcut: item
            .shortcut
            .as_ref()
            .map_or_else(String::new, ToString::to_string),
        tone,
        selected: chosen,
        folder: false,
        detail: item.detail,
    }
    .contents(find_icon);
    let mut button = widget::menu::menu_button(row);
    if chosen {
        button = button.selected(true).class(selected_menu_item());
    }
    if !reason.disables() {
        return button.on_press(item.message).into();
    }
    match reason.words() {
        // A row of a text box's menu, libcosmic's popup outside any window
        // owner: the one menu whose greyed rows still say why in the native
        // tooltip
        Some(reason) => crate::native_tooltip(
            button,
            crate::tooltip::tip_words(reason.to_owned()),
            widget::tooltip::Position::Bottom,
            false,
        ),
        None => button.into(),
    }
}

impl MenuRow {
    pub fn contents<M: 'static>(
        self,
        resolve: fn(&'static str) -> icon::Handle,
    ) -> Vec<Element<'static, M>> {
        let label_style = self.label_style();
        let Self {
            reserve_mark: marks,
            mark,
            icon,
            label,
            shortcut: key,
            tone,
            selected: _,
            folder,
            detail,
        } = self;
        let colours = row_colours(tone);
        let space = Kind::MenuRow.gap();
        let mut row = Vec::with_capacity(7);
        if marks {
            row.push(match mark {
                Some(handle) => widget::icon::icon(handle)
                    .size(LABEL.letter_sized())
                    .class(colours.icon.clone())
                    .into(),
                None => widget::space::horizontal()
                    .width(Length::Fixed(f32::from(LABEL.letter_sized())))
                    .into(),
            });
            row.push(widget::space::horizontal().width(space).into());
        }
        row.push(match icon {
            Some(handle) => {
                let class = colours.of_icon(&handle);
                widget::icon::icon(handle)
                    .size(LABEL.letter_sized())
                    .class(class)
                    .into()
            }
            None => widget::space::horizontal()
                .width(Length::Fixed(f32::from(LABEL.letter_sized())))
                .into(),
        });
        row.push(widget::space::horizontal().width(space).into());
        let text =
            label_style
                .text(label)
                .ellipsize(cosmic::iced::advanced::text::Ellipsize::Middle(
                    cosmic::iced::advanced::text::EllipsizeHeightLimit::Lines(1),
                ));
        let text = text.class(colours.label);
        row.push(match detail {
            Some(detail) => {
                widget::column::with_children(vec![text.into(), DETAIL.text(detail).into()]).into()
            }
            None => text.into(),
        });
        row.push(widget::space::horizontal().into());
        if folder {
            row.push(
                widget::icon::icon(resolve("pan-end-symbolic"))
                    .size(LABEL.letter_sized())
                    .into(),
            );
        } else {
            row.push(LABEL.text(key).class(colours.shortcut).into());
        }
        row
    }
}

fn selected_menu_item() -> theme::Button {
    use cosmic::widget::button::{Catalog, Style};
    fn chosen(mut style: Style, theme: &cosmic::Theme, pressed: bool) -> Style {
        let cosmic = theme.cosmic();
        let component = &cosmic.background(theme.transparent).component;
        let fill = if pressed {
            component.pressed
        } else {
            component.selected_state_color()
        };
        let text = cosmic::iced::Color::from(cosmic.accent_text_color());
        style.background = Some(cosmic::iced::Background::Color(fill.into()));
        style.text_color = Some(text);
        style.icon_color = Some(text);
        style
    }
    theme::Button::Custom {
        active: Box::new(|_, theme| {
            chosen(
                theme.active(false, true, &theme::Button::MenuItem),
                theme,
                false,
            )
        }),
        disabled: Box::new(|theme| theme.disabled(&theme::Button::MenuItem)),
        hovered: Box::new(|_, theme| {
            chosen(
                theme.hovered(false, true, &theme::Button::MenuItem),
                theme,
                false,
            )
        }),
        pressed: Box::new(|_, theme| {
            chosen(
                theme.pressed(false, true, &theme::Button::MenuItem),
                theme,
                true,
            )
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;

    /// A row that is chosen and cannot be picked is still chosen (it says
    /// which option holds; the fade says it cannot be picked): its label
    /// is emphasised, and the menu is measured for it so
    #[test]
    fn a_chosen_row_that_cannot_be_picked_is_measured_as_chosen() {
        let label = "A long option that holds and cannot be picked just now, whatever is tried";
        let mut item = MenuItem::new(label, 0u8);
        item.mark = Some(MenuMark::Radio(true));
        item.disabled_reason = Some("Not now".into());
        let menu = Menu::new().item(item);
        assert!(CHOSEN.width_of(label) > LABEL.width_of(label).ceil());
        let needs = 2.0 * side_room() + MenuRow::label_indent(true) + CHOSEN.width_of(label);
        assert!(
            f32::from(menu.width()) >= needs,
            "{} < {needs}",
            menu.width()
        );
    }

    /// A row's colours, by the one rule both drawings of a menu call: the
    /// shortcut of a row that can be chosen is the household's body grey in
    /// each mode and its destructive label the theme's destructive text
    /// colour; a row that cannot be chosen gives no word a colour of its
    /// own, so its shortcut is its label's colour
    #[test]
    fn a_rows_colours_are_one_rule() {
        fn colour(class: theme::Text, theme: &cosmic::Theme) -> Option<cosmic::iced::Color> {
            match class {
                theme::Text::Custom(style) => style(theme).color,
                theme::Text::Default => None,
                theme::Text::Accent | theme::Text::Color(_) => {
                    panic!("a row's colour is the surface's or read from the theme")
                }
            }
        }
        fn icon(class: &theme::Svg, theme: &cosmic::Theme) -> Option<cosmic::iced::Color> {
            match class {
                theme::Svg::Custom(style) => style(theme).color,
                theme::Svg::Default => None,
            }
        }
        for (theme, grey) in [
            (cosmic::Theme::light(), 0x52),
            (cosmic::Theme::dark(), 0xd0),
        ] {
            let grey = cosmic::iced::Color::from_rgb8(grey, grey, grey);
            let destructive: cosmic::iced::Color = theme.cosmic().destructive_text_color().into();
            let plain = row_colours(RowTone::Plain);
            assert_eq!(colour(plain.label, &theme), None);
            assert_eq!(colour(plain.shortcut, &theme), Some(grey));
            assert_eq!(icon(&plain.icon, &theme), None);
            let stop = row_colours(RowTone::Destructive);
            assert_eq!(colour(stop.label, &theme), Some(destructive));
            assert_eq!(colour(stop.shortcut, &theme), Some(grey));
            assert_eq!(icon(&stop.icon, &theme), Some(destructive));
            let greyed = row_colours(RowTone::Greyed);
            assert_eq!(colour(greyed.label, &theme), None);
            assert_eq!(colour(greyed.shortcut, &theme), None);
            assert_eq!(icon(&greyed.icon, &theme), None);
        }
    }
    use std::rc::Rc;

    fn item(label: &str) -> MenuItem<Rc<str>> {
        MenuItem {
            label: label.into(),
            message: Rc::from(label),
            icon: None,
            shortcut: None,
            mark: None,
            disabled_reason: None,
            destructive: false,
            detail: None,
            copy: None,
        }
    }

    /// Pin: a row's width is its label, its icon column
    /// and mark column (16 + 8 each) and 16 of padding at each side. The
    /// label is measured in its style, so the width follows the interface
    /// size, and a chosen row is measured emphasised
    #[test]
    fn pin_row_width() {
        use crate::view::InterfaceSize;
        let row = |reserve_mark, selected| MenuRow {
            reserve_mark,
            mark: None,
            icon: None,
            label: "Copy".into(),
            shortcut: String::new(),
            tone: RowTone::Plain,
            selected,
            folder: false,
            detail: None,
        };
        let mut widths = Vec::new();
        for size in [
            InterfaceSize::Fourteen,
            InterfaceSize::Sixteen,
            InterfaceSize::Eighteen,
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let label = TextStyle::Interface.width_of("Copy");
            // The sides, and a column for each of the icon and the mark:
            // a letter-sized icon (the size and 2) and a gap of 8
            let column = f32::from(size.pixels()) + 2.0 + 8.0;
            assert_eq!(row(false, false).width(), 32.0 + column + label);
            assert_eq!(row(true, false).width(), 32.0 + 2.0 * column + label);
            let chosen = TextStyle::InterfaceEmphasised.width_of("Copy");
            assert!(chosen > label, "{size:?}");
            assert_eq!(row(false, true).width(), 32.0 + column + chosen);
            widths.push(label);
        }
        assert!(
            widths.is_sorted_by(|a, b| a < b),
            "a larger size is a wider label: {widths:?}"
        );
    }

    /// A menu is as wide as its widest row, and the words of each kind of
    /// row are measured in the style they are drawn in: a second line as a
    /// caption, "Show more" emphasised
    #[test]
    fn a_menus_width_measures_each_kind_of_words_in_its_style() {
        let long = "A second line that is the widest thing in its menu by far";
        let _size =
            crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Eighteen);
        // At 18 the icon's column is a letter-sized icon of 20 and a gap of
        // 8, beside the two sides of 16
        let detail = Menu::new().item(MenuItem::new("Open", Rc::<str>::from("open")).detail(long));
        assert_eq!(
            detail.width(),
            (32.0 + 28.0 + TextStyle::Caption.width_of(long)).ceil() as u16
        );
        let more = Menu::<Rc<str>>::new().more(long, Menu::new().item(item("Hidden")));
        assert_eq!(
            more.width(),
            (32.0 + 28.0 + TextStyle::InterfaceEmphasised.width_of(long)).ceil() as u16
        );
    }

    /// A row's mark, its icon and a branch's arrow are letter-sized beside
    /// its label: 16, 18 and 20 at the three interface sizes, and the
    /// columns kept for them are as wide
    #[test]
    fn a_native_menu_rows_icons_are_letter_sized() {
        use cosmic::iced::Size;
        use cosmic::iced::advanced::{Widget, layout, widget::Tree};
        fn icon(name: &'static str) -> icon::Handle {
            widget::icon::from_name(name).handle()
        }
        let renderer = renderer();
        for (size, letter) in [
            (crate::view::InterfaceSize::Fourteen, 16.0),
            (crate::view::InterfaceSize::Sixteen, 18.0),
            (crate::view::InterfaceSize::Eighteen, 20.0),
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let row = MenuRow {
                reserve_mark: true,
                mark: Some(icon("object-select-symbolic")),
                icon: Some(icon("preferences-color-symbolic")),
                label: "Appearance".into(),
                shortcut: String::new(),
                tone: RowTone::Plain,
                selected: false,
                folder: true,
                detail: None,
            };
            let mut widget = widget::row::with_children(row.contents::<()>(icon));
            let mut tree = Tree::new(&widget as &dyn Widget<(), cosmic::Theme, cosmic::Renderer>);
            let node = widget.layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(400.0, 80.0)),
            );
            let children = node.children();
            for index in [0, 2, 6] {
                assert_eq!(
                    children.get(index).map(|child| child.size()),
                    Some(Size::new(letter, letter)),
                    "icon canvas {index} at {size:?}"
                );
            }
            assert_eq!(
                MenuRow::label_indent(true),
                2.0 * letter + 2.0 * Kind::MenuRow.gap(),
                "{size:?}"
            );
        }
    }

    #[test]
    fn row_width_fits_the_laid_out_label_and_shortcut() {
        use cosmic::iced::advanced::widget::{Id, Operation};
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::iced::{Rectangle, Size};
        struct Texts(Vec<(String, Rectangle)>);
        impl Operation for Texts {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
                self.0.push((text.to_owned(), bounds));
            }
        }
        fn icon(name: &'static str) -> icon::Handle {
            widget::icon::from_name(name).handle()
        }
        use crate::view::InterfaceSize;
        for (selected, size) in [
            (false, InterfaceSize::Fourteen),
            (true, InterfaceSize::Fourteen),
            (true, InterfaceSize::Eighteen),
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let row = MenuRow {
                reserve_mark: true,
                mark: None,
                icon: None,
                label: "A long menu label".into(),
                shortcut: "Ctrl + Shift + C".into(),
                tone: RowTone::Plain,
                selected,
                folder: false,
                detail: None,
            };
            let width = row.width().ceil();
            let element: Element<'static, ()> =
                widget::container(widget::menu::menu_button(row.contents(icon)))
                    .width(Length::Fixed(width))
                    .into();
            let mut renderer = renderer();
            let mut ui = UserInterface::build(
                element,
                Size::new(width, 60.0),
                Cache::default(),
                &mut renderer,
            );
            let mut texts = Texts(Vec::new());
            ui.operate(&renderer, &mut texts);
            let label = texts
                .0
                .iter()
                .find(|(text, _)| text == "A long menu label")
                .unwrap()
                .1;
            let key = texts
                .0
                .iter()
                .find(|(text, _)| text == "Ctrl + Shift + C")
                .unwrap()
                .1;
            let style = if selected { CHOSEN } else { LABEL };
            assert!(
                label.width + 0.5 >= style.width_of("A long menu label"),
                "selected={selected} at {size:?}, row_width={width}, label={label:?}, measured_label={}",
                style.width_of("A long menu label")
            );
            assert!(
                key.width + 0.5 >= LABEL.width_of("Ctrl + Shift + C"),
                "selected={selected} at {size:?}, row_width={width}, shortcut={key:?}, measured_shortcut={}",
                LABEL.width_of("Ctrl + Shift + C")
            );
            // The shortcut is in the label's style whatever the row's label
            // is in: it has its own width in that style and no more
            assert!(
                key.width <= LABEL.width_of("Ctrl + Shift + C") + 1.0,
                "selected={selected} at {size:?}: {key:?} against {}",
                LABEL.width_of("Ctrl + Shift + C")
            );
            assert_eq!(key.height, LABEL.line(), "selected={selected} at {size:?}");
            assert!(label.x + label.width <= key.x);
        }
    }

    /// A second line in the older list (a text box's own menu) is in the
    /// style of a row's second line: its line and its width, at each
    /// interface size, under the label
    #[test]
    fn a_second_line_of_the_older_list_is_in_its_style() {
        use cosmic::iced::advanced::widget::{Id, Operation};
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::iced::{Rectangle, Size};
        struct Texts(Vec<(String, Rectangle)>);
        impl Operation for Texts {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
                self.0.push((text.to_owned(), bounds));
            }
        }
        fn icon(name: &'static str) -> icon::Handle {
            widget::icon::from_name(name).handle()
        }
        const DETAIL_WORDS: &str = "~/Documents/Household";
        for size in crate::view::InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let row = MenuRow {
                reserve_mark: false,
                mark: None,
                icon: None,
                label: "Open in Files".into(),
                shortcut: String::new(),
                tone: RowTone::Plain,
                selected: false,
                folder: false,
                detail: Some(DETAIL_WORDS.into()),
            };
            let element: Element<'static, ()> =
                widget::row::with_children(row.contents(icon)).into();
            let mut renderer = renderer();
            let mut ui = UserInterface::build(
                element,
                Size::new(600.0, 200.0),
                Cache::default(),
                &mut renderer,
            );
            let mut texts = Texts(Vec::new());
            ui.operate(&renderer, &mut texts);
            let find = |words: &str| {
                texts
                    .0
                    .iter()
                    .find(|(text, _)| text == words)
                    .map(|(_, bounds)| *bounds)
            };
            let (Some(label), Some(detail)) = (find("Open in Files"), find(DETAIL_WORDS)) else {
                panic!("both lines are drawn as text at {size:?}");
            };
            assert_eq!(detail.height, DETAIL.line(), "{size:?}");
            assert!(
                (detail.width - DETAIL.width_of(DETAIL_WORDS)).abs() <= 1.0,
                "{size:?}: {detail:?} against {}",
                DETAIL.width_of(DETAIL_WORDS)
            );
            assert_eq!(detail.y, label.y + LABEL.line(), "{size:?}");
        }
    }

    #[test]
    fn separators_and_destructive_tail_are_normalized_at_each_level() {
        let mut stop = item("Stop");
        stop.destructive = true;
        let sub = Menu::new().item(stop.clone()).item(item("Find"));
        let menu = Menu::new()
            .divider()
            .item(item("Open"))
            .item(stop)
            .divider()
            .divider()
            .folder("More", sub)
            .divider();
        assert_eq!(
            menu.outline(),
            [
                "Open",
                "—",
                "More ▸",
                "  Find",
                "  —",
                "  Stop\tdestructive",
                "—",
                "Stop\tdestructive"
            ]
        );
        assert!(Menu::<Rc<str>>::new().divider().is_empty());
    }

    /// A destructive row with a mark is a choice: it is drawn destructive
    /// and it stays in its group, where a destructive action goes to the
    /// last group
    #[test]
    fn a_destructive_choice_is_drawn_destructive_and_stays_in_its_place() {
        let mut stop = item("Stop");
        stop.destructive = true;
        let mut choice = stop.clone();
        choice.mark = Some(MenuMark::Radio(false));
        assert_eq!(item("Open").tone(), RowTone::Plain);
        assert!(stop.tone() == RowTone::Destructive && stop.goes_to_the_tail());
        assert!(choice.tone() == RowTone::Destructive && !choice.goes_to_the_tail());
        // One that cannot be chosen is drawn grey, and is still a
        // destructive action in its place
        let mut greyed = stop.clone();
        greyed.disabled_reason = Some("Nothing to stop".into());
        assert!(greyed.tone() == RowTone::Greyed && greyed.goes_to_the_tail());
        let menu = Menu::new().item(choice).item(stop).item(item("Open"));
        assert_eq!(
            menu.outline(),
            ["[ ] Stop", "[ ] Open", "—", "[ ] Stop\tdestructive"]
        );
    }

    #[test]
    fn mapping_preserves_marks_disabled_reasons_and_rc_messages() {
        let mut option = item("View");
        option.mark = Some(MenuMark::Radio(true));
        option.disabled_reason = Some("Not now".into());
        let menu = Menu::new()
            .item(option)
            .append(Menu::new().item(item("Copy")));
        let mapped = menu.clone().map(|message| message.len());
        assert_eq!(
            mapped.outline(),
            ["[x] View\tgreyed: Not now", "—", "[ ] Copy"]
        );
        assert!(
            matches!(&mapped.rows()[0], Row::Item(item) if item.message == 4 && item.mark == Some(MenuMark::Radio(true)))
        );
        assert_eq!(menu.rows().len(), 3);
    }

    /// A row that is on or off has a check while it is on and room for one while
    /// it is off, and sends the value it is to have
    #[test]
    fn a_toggle_sends_the_other_value() {
        for on in [false, true] {
            let row = MenuItem::toggle("Show grid", on, |on| on);
            assert_eq!(row.mark, Some(MenuMark::Check(on)));
            assert_eq!(row.message, !on);
            assert!(row.disabled_reason.is_none());
        }
    }

    #[test]
    fn disabled_checked_row_draws_its_mark_and_does_not_activate() {
        use cosmic::iced::advanced::clipboard;
        use cosmic::iced::advanced::renderer::{Headless, Style};
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        use cosmic::iced::{Color, Event, Point, Size, mouse};
        fn icon(_: &'static str) -> icon::Handle {
            widget::icon::from_svg_bytes(&b"<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><rect x='2' y='2' width='12' height='12' fill='white'/></svg>"[..])
        }
        fn paint(checked: bool, disabled: bool) -> (Vec<u8>, Vec<Rc<str>>) {
            let mut item = item("Option");
            item.mark = Some(MenuMark::Check(checked));
            item.disabled_reason = disabled.then(|| "Not now".into());
            let element = item_element(item, true, icon);
            let mut renderer = renderer();
            let size = Size::new(240.0, 48.0);
            let mut ui = UserInterface::build(element, size, Cache::default(), &mut renderer);
            let cursor = mouse::Cursor::Available(Point::new(80.0, 16.0));
            let mut messages = Vec::new();
            for event in [
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ] {
                let _ = ui.update(
                    &[event],
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
            }
            ui.draw(
                &mut renderer,
                &cosmic::Theme::default(),
                &Style {
                    text_color: Color::WHITE,
                    ..Style::default()
                },
                mouse::Cursor::Unavailable,
            );
            let pixels = renderer.screenshot(Size::new(240, 48), 1.0, Color::BLACK);
            (pixels, messages)
        }
        let (checked, disabled_messages) = paint(true, true);
        let (unchecked, _) = paint(false, true);
        assert_ne!(
            checked, unchecked,
            "a disabled checked row still draws its mark"
        );
        assert!(
            disabled_messages.is_empty(),
            "a disabled row cannot activate"
        );
        let (_, enabled_messages) = paint(true, false);
        assert_eq!(enabled_messages, [Rc::<str>::from("Option")]);
    }

    /// The reason a greyed row of a text box's menu gives is a plain tip's
    /// words, in the Interface style: its bubble is one line of that style
    /// and the tip's padding high, and as wide as the words in that style
    /// and the padding, at every interface size
    #[test]
    fn a_greyed_rows_reason_in_a_text_boxs_menu_is_in_the_interface_style() {
        use crate::text_style::TextStyle;
        use cosmic::iced::advanced::{Layout, Shell, clipboard, layout, widget::Tree};
        use cosmic::iced::{Event, Point, Rectangle, Size, Vector, mouse};
        fn icon(name: &'static str) -> icon::Handle {
            widget::icon::from_name(name).handle()
        }
        const REASON: &str = "Select some text first";
        let renderer = renderer();
        let viewport = Rectangle::with_size(Size::new(400.0, 200.0));
        for size in crate::view::InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let mut copy = item("Copy");
            copy.disabled_reason = Some(REASON.into());
            let mut row = item_element(copy, false, icon);
            let mut tree = Tree::new(row.as_widget());
            let node = row.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, viewport.size()),
            );
            // The pointer on the row, which is when its tip is shown
            let at = Point::new(20.0, node.size().height / 2.0);
            row.as_widget_mut().update(
                &mut tree,
                &Event::Mouse(mouse::Event::CursorMoved { position: at }),
                Layout::new(&node),
                mouse::Cursor::Available(at),
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut Vec::new()),
                &viewport,
            );
            let mut tip = row
                .as_widget_mut()
                .overlay(
                    &mut tree,
                    Layout::new(&node),
                    &renderer,
                    &viewport,
                    Vector::ZERO,
                )
                .expect("a greyed row under the pointer shows its reason");
            let shown = tip.as_overlay_mut().layout(&renderer, viewport.size());
            let [bubble] = shown.children() else {
                panic!("the tip is one bubble: {shown:?}");
            };
            let padding = crate::tooltip::tip_padding();
            assert_eq!(
                bubble.size().height,
                TextStyle::Interface.line() + padding.top + padding.bottom,
                "{size:?}"
            );
            assert_eq!(
                bubble.size().width,
                TextStyle::Interface.width_of(REASON) + padding.left + padding.right,
                "{size:?}"
            );
        }
    }

    #[test]
    fn native_trees_accept_non_send_messages_and_disabled_rows() {
        fn icon(name: &'static str) -> icon::Handle {
            widget::icon::from_name(name).handle()
        }
        let mut disabled = item("Copy");
        disabled.disabled_reason = Some("Select text".into());
        let trees = Menu::new().item(item("Open")).item(disabled).trees(icon);
        assert_eq!(trees.len(), 2);
    }

    #[test]
    fn long_labels_and_submenus_determine_width() {
        let long = "A label long enough to need more than the narrowest menu";
        let menu = Menu::new().folder("More", Menu::new().item(item(long)));
        assert!(menu.width() > MENU_MIN_WIDTH);
        assert_eq!(Menu::new().item(item("Copy")).width(), MENU_MIN_WIDTH);
    }
}
