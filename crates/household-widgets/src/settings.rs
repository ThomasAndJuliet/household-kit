// SPDX-License-Identifier: GPL-3.0-only

//! The Settings components: a setting's row and a section of settings, as
//! parts of a view (`view`), and the page of them ([`SettingsPage`]).
//!
//! A Settings page is sections, each a heading over a card, and a card is
//! items one under another with a line between them. Most items are a
//! setting's row: the setting's title, a description under it, and the
//! control that changes it. An application writes what its settings are
//! and nothing of how they are laid out:
//!
//! ```
//! use household_widgets::settings::{SettingRow, SettingsSection};
//! use household_widgets::view::{Label, Part};
//!
//! fn appearance<'a, Message: 'static>(theme: Part<'a, Message>, thicken: Part<'a, Message>) -> Part<'a, Message> {
//!     SettingsSection::new("appearance", "Appearance")
//!         .rows([
//!             (
//!                 "theme",
//!                 SettingRow::new("Theme", theme).description("Light or dark, or as the system is."),
//!             ),
//!             ("thicken-text", SettingRow::new("Thicken text", thicken)),
//!         ])
//!         .part("about", ["Version"], Label::new("Version 1.0"))
//!         .into()
//! }
//! ```
//!
//! **What the kit decides.** The spaces are the kinds' (`spacing`'s
//! table): a section is `SettingsSection`, its card `SettingsCard`, and
//! every item of the card has the card's row kind, `SettingRow`, whose
//! inset is the same edge for every item, a row or not. The card's tone,
//! its corners and the lines between its items are the card kind's
//! surface (`surface`), so no item is a divider and no application styles
//! a container. A row arranges its label and its control by the room it
//! is given ([`SettingRow`]).
//!
//! **Names.** A section is named by its id, its card is `card`, and each
//! item is named by its setting, with the id the application gives with
//! it: `appearance/card/theme`. An id is what a link goes to and what a
//! specification calls the part. It is also what keeps an item's
//! state: a card's items come and go (a filter hides a row, a provider is
//! added), and an item keeps what is in it, the text being typed or an
//! open dropdown, because it is matched by its id among the card's
//! items and not by its place. That is true of every item, a row or not.
//!
//! **What a row says beside its setting.** A setting that is not at its
//! default has a dot after its title, and a row has a menu: the
//! application's items for the setting, and "Reset to default"
//! ([`SettingRow::changed`], [`SettingRow::menu`]).
//!
//! **A setting that several applications share.** The household's applications
//! may keep one value of a setting between them. A row of such a setting has
//! a chain after its control, which says whether the setting follows that
//! value or is this application's own, and makes it the other
//! ([`SettingRow::shared`]).
//!
//! **What belongs to a setting.** What does not fit beside a setting, such as
//! the list it is about, stands under its row ([`SettingRow::under`]). Settings
//! that belong to a setting are settings of their own, and stand after it one
//! indent in, while they are asked for
//! ([`SettingsSection::inner`]).
//!
//! **What a search and a link show.** The words of a search are marked in a
//! row's label and a section's heading, and the item a link went to is
//! highlighted by its card. Neither moves anything. The page says both for every
//! section, from its [`State`], and an application says neither.

use crate::button::ButtonLook;
use crate::menu::FindIcon;
use crate::spacing::{Kind, toggle_height};
use crate::view::{
    ActionButton, Extent, Group, IconToggle, IntoPart, Label, Leaf, Level, Measure, Menu, MenuItem,
    Name, Part, SearchWords, SeenWithin, Text, TextStyle, Value, column, frame, line, measures,
    own_root, row, sideways,
};
use cosmic::widget::icon;
use cosmic::{Element, widget};
use std::borrow::Cow;
use std::rc::Rc;

#[path = "settings_filter.rs"]
mod filter;
#[path = "settings_page.rs"]
pub(crate) mod page;
#[path = "settings_state.rs"]
mod state;
pub use page::{PageWords, SettingsPage};
pub use state::{Action, State};

/// How large the dot of a changed setting is, as the specification draws it
/// (`setting-row/label/changed`).
const DOT: f32 = 6.0;

/// What a row says of a setting that can be reset, in the application's
/// language ([`SettingRow::changed`]).
#[derive(Clone, Debug)]
pub struct ResetWords {
    /// The menu's item: "Reset to default"
    pub reset: String,
    /// Why there is nothing to reset: "This setting is already at its
    /// default"
    pub at_default: String,
    /// The tip of the dot: "Changed from its default"
    pub changed: String,
}

/// What a row says and shows of a setting that several applications share, in
/// the application's language ([`SettingRow::shared`]).
#[derive(Clone, Debug)]
pub struct SharedWords {
    /// What makes the setting follow the shared value again: "Use shared". The
    /// row's button and the menu's item
    pub use_shared: String,
    /// What makes the setting this application's own: "Set for this app only".
    /// The menu's item, and the name of the chain, which is on while that is so
    pub set_own: String,
    /// The chain's tip while the setting follows the shared value: "Shared by
    /// every app. Click to set it for this app only"
    pub follows: String,
    /// The chain's tip while the setting is this application's own: "Set for
    /// this app only. Click to share it again"
    pub is_own: String,
    /// The menu's item in place of [`ResetWords::reset`] while the setting
    /// follows the shared value, as a reset then writes for every application:
    /// "Reset to default for every app"
    pub reset_for_all: String,
    /// Finds the application's own drawings of a chain, `link-symbolic`, and of
    /// a broken one, `link-broken-symbolic`: COSMIC's icon theme has neither.
    /// It is the function an application gives its window for the marks of its
    /// menus ([`WindowUi::new`](crate::window::WindowUi::new))
    pub find_icon: FindIcon,
}

/// Where a setting's row is: what holds it. The specification draws the
/// row in each place and tells them apart by the property of this name
/// (`Place=Card`, `Place=Panel`), and each has a row kind of its own in
/// the table of spaces, which differ by their room at the sides.
///
/// A row's holder gives the place: a section gives the card
/// ([`SettingsSection::rows`]). No application says one, and nothing of
/// the kit takes one from an application. It is a type of two values, and
/// not a kind, because a row is in one of these two places and in no
/// other: a row in a page's kind or a card's would be no row of the
/// specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// An item of a section's card.
    Card,
    /// A row of a panel, which stands beside the content and has less
    /// room at its sides.
    Panel,
}

impl Place {
    /// The row kind of this place (`spacing`'s table).
    pub(crate) fn kind(self) -> Kind {
        match self {
            Self::Card => Kind::SettingRow,
            Self::Panel => Kind::PanelSettingRow,
        }
    }

    /// The kind of what stands under a row of this place
    /// ([`SettingRow::under`]).
    fn kind_under(self) -> Kind {
        match self {
            Self::Card => Kind::SettingUnder,
            Self::Panel => Kind::PanelSettingUnder,
        }
    }

    /// The place the specification calls `name` in its `Place` property;
    /// none for a name that is no place of a row.
    #[cfg(test)]
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "Card" => Some(Self::Card),
            "Panel" => Some(Self::Panel),
            _ => None,
        }
    }
}

/// One setting: its title, a description under it where there is one, and
/// the control that changes it. The control is any part of a view: a
/// switch, a dropdown, a group of them. A setting whose effect is better
/// seen than read has a preview too ([`preview`](Self::preview)): a
/// sample of what it changes.
///
/// **It arranges itself by the room it is given**, in the first of these
/// stages that fits. They are one list. The second is in it only for a row
/// with a preview, so a row without one has the other three and no more:
///
/// 1. beside one another: the label, then the preview, then the control.
///    The control is at the right edge, with a preview or without, so the
///    controls of a card stand under one another. The label takes the
///    room the others leave, and where there is less its text wraps, down
///    to the label floor
///    ([`measures::LABEL`](crate::view::measures::LABEL));
/// 2. the preview under the row: the label and the control beside one
///    another as before, and the preview under them at the left, whole;
/// 3. one under another, each whole: the label, the control, the preview;
/// 4. the same, with the control in a strip that scrolls sideways, and
///    the preview in another: where the row is narrower than one of them.
///
/// In each it has the row kind of the place it is in ([`Place`]), which
/// its holder gives: the kind's inset round the label and the control,
/// the kind's gap between them, and the kind's least height, so a row of
/// one line with a switch is as high as a row with a dropdown. No
/// application says a place, and none chooses a row's inset.
///
/// **Where the control stands beside a label of several lines** is not
/// decided. Here it is in the middle of the row's height, as the first
/// stage's row puts every part and as the row is drawn. The applications
/// today put it level with the label's first lines by a widget of their
/// own (`level`), and a plan has no word for that: a row puts its parts
/// in the middle of its height, or all of them at its top.
///
/// **What belongs to the setting** and does not fit beside it stands under all
/// of that ([`under`](Self::under)), in every stage. The stages do not know of
/// it: the row is in the one it would be in without it, so nothing of the row
/// moves as it comes, goes or grows.
///
/// A row is not a part by itself: a section makes it one
/// ([`SettingsSection::rows`]), in the card's row kind and under the
/// setting's name.
///
/// **The row of a shared setting** ([`shared`](Self::shared)) has a line of
/// parts where another has its control: the button "Use shared", the control
/// and the chain, `GroupSeparate` apart. The button is the chain's own act in
/// words, and the chain, its tip and the row's menu say it too; so it is the
/// first thing to go where room is short. Each of stages 1 and 2 is then two, the
/// same with the button and without it, and under the label there is none. In
/// stage 4 the line scrolls as one. While the setting follows the shared value
/// the button is unseen and keeps its room, so a turn of the chain moves
/// nothing: not a line of the label, not the stage.
///
/// **A control that grows** (a slider, a field) has the width it prefers beside
/// the label, so that the label has the rest, and the row's width under it.
///
/// **Its control is called by its title** to assistive technology, where the
/// application called it nothing else ([`IntoPart::called`]). **Why it cannot be
/// used is said once**: a control that is disabled for the very words of the
/// row's description has no tip of them, and assistive technology reads them as
/// the description alone.
///
/// **It has one menu**, where it was told [`menu`](Self::menu),
/// [`changed`](Self::changed) or [`shared`](Self::shared): the application's
/// items, and after them, as a group of their own, the row's. A row that was
/// told none of them has none.
///
/// ```
/// use household_widgets::settings::{ResetWords, SettingRow};
/// use household_widgets::view::{Menu, MenuItem, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     CopyName,
///     ResetTheme,
/// }
///
/// fn theme<'a>(
///     control: Part<'a, Message>,
///     is_default: bool,
///     words: &ResetWords,
/// ) -> SettingRow<'a, Message> {
///     SettingRow::new("Theme", control)
///         .menu(Menu::new().item(MenuItem::new("Copy its name", Message::CopyName)))
///         .changed(!is_default, Message::ResetTheme, words)
/// }
/// ```
pub struct SettingRow<'a, Message> {
    title: Cow<'a, str>,
    description: Cow<'a, str>,
    control: Part<'a, Message>,
    preview: Option<Part<'a, Message>>,
    /// What belongs to the setting and stands under the row
    under: Option<Part<'a, Message>>,
    /// The application's items for the setting. None where the row was not
    /// told [`menu`](Self::menu).
    menu: Option<Menu<Message>>,
    reset: Option<Reset<Message>>,
    shared: Option<Shared<'a, Message>>,
    /// The words of a search that found it, which are marked in its title and
    /// its description. The page says them (`SettingsSection::filtered`).
    pub(crate) words: SearchWords,
}

/// What a row's holder knows of the card the row is in, which the row is
/// arranged by. The default is a row that is in none, or by itself in one.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct InItsCard {
    /// Whether a row of the card has a chain: then one that has none keeps the
    /// room of one beside its control ([`SettingsSection`]).
    has_a_chain: bool,
    /// Whether the row stands one indent in, as it belongs to the setting
    /// before it ([`SettingsSection::inner`]): then its label comes down to
    /// less.
    is_set_in: bool,
}

impl InItsCard {
    /// The least width of the row's label
    fn label_floor(self) -> Measure {
        if self.is_set_in {
            page::measures::INNER_LABEL
        } else {
            measures::LABEL
        }
    }
}

/// What a row knows of a setting that may follow a shared value: whether it
/// does, and the three things that send the one message, which says where to
struct Shared<'a, Message> {
    follows: bool,
    /// The button, unseen while the setting follows
    use_shared: Part<'a, Message>,
    chain: Part<'a, Message>,
    item: MenuItem<Message>,
    /// What the item of a reset reads while the setting follows
    reset_for_all: String,
}

/// What a row knows of a setting that can be reset
struct Reset<Message> {
    /// Whether the setting is not at its default
    changed: bool,
    message: Message,
    words: ResetWords,
}

impl<Message> Reset<Message> {
    /// The row's own item, which reads `for_all` where the reset writes for
    /// every application. It is there always, and says why where it cannot be
    /// chosen.
    fn item(self, for_all: Option<String>) -> MenuItem<Message> {
        MenuItem {
            icon: Some(icon::from_name("edit-undo-symbolic").handle()),
            ..MenuItem::new(for_all.unwrap_or(self.words.reset), self.message)
        }
        .disabled((!self.changed).then_some(self.words.at_default))
    }
}

impl<'a, Message: 'static> SettingRow<'a, Message> {
    /// The row of a setting called `title`, changed by `control`.
    pub fn new(title: impl Into<Cow<'a, str>>, control: impl Into<Part<'a, Message>>) -> Self {
        Self {
            title: title.into(),
            description: Cow::default(),
            control: control.into(),
            preview: None,
            under: None,
            menu: None,
            reset: None,
            shared: None,
            words: SearchWords::default(),
        }
    }

    /// With `description` under the title, in the Caption style. An empty
    /// description is none.
    pub fn description(mut self, description: impl Into<Cow<'a, str>>) -> Self {
        self.description = description.into();
        self
    }

    /// With `preview` beside or under the row: a sample of what the
    /// setting changes (a line of text in the chosen face, a swatch of the
    /// chosen colours). It is any part of a view, and it keeps its own
    /// width: the row moves it under the label where there is no room
    /// beside, and scrolls it sideways where the row is narrower than it
    /// (the type's documentation).
    pub fn preview(mut self, preview: impl Into<Part<'a, Message>>) -> Self {
        self.preview = Some(preview.into());
        self
    }

    /// With `part` under the row: something that belongs to the setting and
    /// does not fit beside it, such as the list of what "Add" at the row's end
    /// adds to. It stands one indent in, and is as wide as the row; where it
    /// needs more than that, it scrolls sideways by itself. It is named
    /// `under`. What the setting is, and what changes it, is beside it, so it is
    /// no place for another setting: those are the section's
    /// ([`SettingsSection::inner`]).
    ///
    /// A setting that has something there now and then is told this word
    /// always, with a part that has nothing in it when there is nothing, so that
    /// its control keeps its state (an open list) as that comes and goes.
    ///
    /// ```
    /// use household_widgets::settings::SettingRow;
    /// use household_widgets::view::{ActionButton, Kind, Label, Part, column};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     AddFolder,
    /// }
    ///
    /// fn folders<'a>(paths: &'a [String]) -> SettingRow<'a, Message> {
    ///     let add = ActionButton::secondary("Add folder", Message::AddFolder);
    ///     let lines = paths.iter().map(|path| Label::new(path).one_line().into());
    ///     SettingRow::new("Folders", add).under(column(Kind::RowList, lines))
    /// }
    /// ```
    pub fn under(mut self, part: impl Into<Part<'a, Message>>) -> Self {
        self.under = Some(part.into());
        self
    }

    /// With `menu` as the application's items for this setting, in the
    /// row's one menu (the type's documentation).
    pub fn menu(mut self, menu: Menu<Message>) -> Self {
        self.menu = Some(menu);
        self
    }

    /// Of a setting that has a default: `changed` says that it is not at it
    /// now, and `reset` puts it back.
    ///
    /// A changed setting has a dot after its title, which says so in its tip,
    /// and "Reset to default" in the row's menu sends `reset`. At its default
    /// the dot is not drawn and the item cannot be chosen, and says why. The
    /// dot's room is kept either way, so a change never wraps the title anew:
    /// so a setting with a default is told this word always, whatever its
    /// value is.
    pub fn changed(mut self, changed: bool, reset: Message, words: &ResetWords) -> Self {
        self.reset = Some(Reset {
            changed,
            message: reset,
            words: words.clone(),
        });
        self
    }

    /// Of a setting that has a value the household's applications share:
    /// `follows` says that it takes that value now, and not one of this
    /// application's own.
    ///
    /// `message` is given **where to**: whether the setting is to follow. While
    /// it follows that is no, it is set for this application only, and while it
    /// does not it is yes, it follows again. So a second click, made before the first has
    /// come back in a view, is the same act once more. The chain, "Use shared"
    /// and the item in the row's menu all send it.
    ///
    /// A setting with a shared value is told this word always, whichever it
    /// takes, so that a change moves nothing (the type's documentation); and no
    /// row is told it while the application does not read the shared values.
    ///
    /// **What [`changed`](Self::changed) means then.** The value is not the
    /// default, wherever it comes from. Reset writes where a change of the
    /// control does, which is for every application while the setting follows;
    /// so its item reads [`SharedWords::reset_for_all`] then, whichever of the
    /// two words the row was told first.
    ///
    /// ```
    /// use household_widgets::settings::{SettingRow, SharedWords};
    /// use household_widgets::view::Part;
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     /// The theme takes the shared value, or keeps its present one for
    ///     /// this application only.
    ///     ThemeFollows(bool),
    /// }
    ///
    /// fn theme<'a>(
    ///     control: Part<'a, Message>,
    ///     follows: bool,
    ///     words: &SharedWords,
    /// ) -> SettingRow<'a, Message> {
    ///     SettingRow::new("Theme", control).shared(follows, Message::ThemeFollows, words)
    /// }
    /// ```
    pub fn shared(
        mut self,
        follows: bool,
        message: impl Fn(bool) -> Message,
        words: &SharedWords,
    ) -> Self
    where
        Message: Clone,
    {
        let message = message(!follows);
        let link = || (words.find_icon)("link-symbolic");
        let broken = || (words.find_icon)("link-broken-symbolic");
        let (icon, tip) = if follows {
            (link(), &words.follows)
        } else {
            (broken(), &words.is_own)
        };
        let chain = IconToggle::new(icon, words.set_own.as_str(), !follows, |_| message.clone());
        let use_shared = ActionButton::tertiary(words.use_shared.as_str(), message.clone());
        // An item's icon is what choosing it does.
        let (does, icon) = if follows {
            (&words.set_own, broken())
        } else {
            (&words.use_shared, link())
        };
        self.shared = Some(Shared {
            follows,
            use_shared: use_shared.unseen(follows),
            chain: chain.tooltip(tip.as_str()),
            item: MenuItem {
                icon: Some(icon),
                ..MenuItem::new(does.as_str(), message)
            },
            reset_for_all: words.reset_for_all.clone(),
        });
        self
    }

    /// The row's label: its title and, under it, its description. The label
    /// of a setting that can be reset has the dot's room after the title, and
    /// the dot is a part of its own there (`label/changed`), as it has a tip.
    fn label(
        title: Cow<'a, str>,
        description: Cow<'a, str>,
        words: &SearchWords,
        reset: Option<&Reset<Message>>,
        floor: Measure,
        kind: Kind,
    ) -> Part<'a, Message> {
        let Some(reset) = reset else {
            return Label::new(title)
                .description(description)
                .marking(words)
                .shrinks_to(floor)
                .grows()
                .named("label");
        };
        let dot = Dot
            .tooltip(reset.words.changed.clone())
            .unseen(!reset.changed)
            .named("changed");
        // The title is as wide as its words, so that the dot is beside them,
        // and gives way as far as the label does: the label has the floor.
        let title = Label::new(title)
            .marking(words)
            .fixed()
            .shrinks_to(Extent::characters(1));
        let mut lines = vec![line(kind, [title, dot])];
        if !description.is_empty() {
            // In the style of a label's second text
            let description = Text::new(TextStyle::Caption, description).marking(words);
            lines.push(description.into_part());
        }
        // The gap is the one between a label's two texts, `Label`'s own. The
        // frame, of the same kind, adds no room: it takes the width the row
        // gives the label, as one text does, where the words are narrower.
        frame(Kind::RowList, column(Kind::RowList, lines))
            .shrinks_to(floor)
            .grows()
            .named("label")
    }

    /// The row as a part, in `place`, where its holder is, and as the holder
    /// says of its `card`: its stages, each a container of the place's row kind
    /// ([`Place::kind`]).
    ///
    /// **The names are one rule.** The row's parts are `label`, `preview`,
    /// `control`, `chain`, `use-shared` and `under`, each directly under the row in
    /// every stage that has it, so a link, a specification and a test find each at one
    /// path whatever the room. A line of the row that holds one part has that
    /// part's name: in the last stage `control` and `preview` are the strips
    /// the two scroll in, each of which has its part's place in the row. A
    /// line that holds several parts is no part of its own and has no name,
    /// also where it scrolls: the parts are named as they are in every other
    /// stage.
    ///
    /// **The stages are said here once**, as one list in which the
    /// preview is put where there is one: the type's documentation numbers
    /// them.
    ///
    /// A section gives the card. Nothing of the kit holds rows in a panel
    /// yet, so the panel is given by the kit's own tests alone, which hold
    /// the row against its drawing in a panel.
    pub(crate) fn in_place(self, place: Place, card: InItsCard) -> Part<'a, Message> {
        let kind = place.kind();
        let title: Rc<str> = Rc::from(&*self.title);
        let description: Rc<str> = Rc::from(&*self.description);
        // The label says how it shares width itself, as every text that
        // wraps does (`Width::wrapping_text`): the row adds no word.
        let label = Self::label(
            self.title,
            self.description,
            &self.words,
            self.reset.as_ref(),
            card.label_floor(),
            kind,
        );
        let (item, for_all, shared) = match self.shared {
            Some(shared) => {
                let button = shared.use_shared.named("use-shared");
                (
                    Some(shared.item),
                    shared.follows.then_some(shared.reset_for_all),
                    Some((button, shared.chain.named("chain"))),
                )
            }
            None => (None, None, None),
        };
        // The application's items, then the row's own as a group after them
        let reset = self.reset.map(|reset| reset.item(for_all));
        let own = reset.into_iter().chain(item).fold(None, |own, item| {
            Some(own.unwrap_or_else(Menu::new).item(item))
        });
        let menu = match (self.menu, own) {
            (Some(items), Some(own)) if !items.is_empty() => Some(items.append(own)),
            (_, Some(own)) => Some(own),
            (items, None) => items,
        };
        // The preview keeps its own width, whatever part it is: a text
        // that wraps would else be widened and squeezed with the label.
        let preview = self.preview.map(IntoPart::fixed);
        // Assistive technology is told of the control what names it on the
        // screen: the label beside it.
        // And what is read there already, a reason too, it does not say again.
        let control = self.control.called(title).beside(description);
        let whole = || control.clone().named("control");
        // What may stand beside the label, the line that needs more room first:
        // the control, and with it the chain and its button (the type's
        // documentation).
        let and_the_chain = |chain: Part<'a, Message>| [whole(), chain];
        // One that grows would share the room beside the label with it.
        let beside_a_label = |chain| {
            let [whole, chain] = and_the_chain(chain);
            [whole.fixed(), chain]
        };
        let beside_it = match &shared {
            Some((button, chain)) => {
                let with_the_button = std::iter::once(button.clone());
                vec![
                    row(
                        Kind::GroupSeparate,
                        with_the_button.chain(beside_a_label(chain.clone())),
                    ),
                    row(Kind::GroupSeparate, beside_a_label(chain.clone())),
                ]
            }
            None if card.has_a_chain => {
                let room = ChainsRoom.into_part();
                vec![row(Kind::GroupSeparate, beside_a_label(room))]
            }
            None => vec![whole().fixed()],
        };
        // What stands under it
        let under_it = || match &shared {
            Some((_, chain)) => row(Kind::GroupSeparate, and_the_chain(chain.clone())),
            None => whole(),
        };
        let sample = || preview.clone().map(|preview| preview.named("preview"));
        // What a stage holds, in order, without what the row has not.
        let of = |parts: [Option<Part<'a, Message>>; 3]| parts.into_iter().flatten();
        // 1. Beside one another, the control and its line last.
        let beside = (beside_it.iter()).map(|held| {
            row(
                kind,
                of([Some(label.clone()), sample(), Some(held.clone())]),
            )
        });
        // 2. The preview under the row. The label and the control are a
        // line of the kind, its gap apart; the column has the inset.
        let under = beside_it.iter().filter_map(|held| {
            let first = line(kind, [label.clone(), held.clone()]);
            Some(column(kind, [first, sample()?]))
        });
        // 3. One under another.
        let stacked = column(kind, of([Some(label.clone()), Some(under_it()), sample()]));
        // 4. And each line that may be wider than the row in a strip that
        // scrolls sideways, under its part's name where it holds one.
        let strip = match &shared {
            Some(_) => sideways(under_it()).into_part(),
            None => sideways(control.clone()).named("control"),
        };
        let last = column(
            kind,
            of([
                Some(label.clone()),
                Some(strip),
                (preview.clone()).map(|preview| sideways(preview).named("preview")),
            ]),
        );
        let row = own_root(beside.chain(under).chain([stacked]), last);
        // What belongs to the setting, under the row and no part of its stages:
        // a second stage list, as it finds its own room.
        let row = match self.under {
            Some(part) => {
                let part = own_root([part.clone()], sideways(part));
                let part = frame(Kind::Indented, part.grows().named("under"));
                let under = frame(place.kind_under(), part.grows()).grows();
                column(Kind::RowList, [row, under])
            }
            None => row,
        };
        match menu {
            Some(menu) => row.menu(menu),
            None => row,
        }
    }
}

/// The room of a chain in a row that has none: as large as an [`IconToggle`],
/// and nothing. It stands as one does, by the picture that would be in it, so
/// that the controls before it are in line with those of the rows that have one
#[derive(Clone, Debug, Value)]
struct ChainsRoom;

impl<'a, Message: 'a> Leaf<'a, Message> for ChainsRoom {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let side = toggle_height();
        widget::space().width(side).height(side).into()
    }

    fn seen_within(&self, _: Level) -> SeenWithin {
        ButtonLook::Icon.seen_within(true, toggle_height())
    }
}

/// The dot after the title of a changed setting
#[derive(Clone, Debug, Value)]
struct Dot;

impl<'a, Message: 'a> Leaf<'a, Message> for Dot {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let room = widget::space().width(DOT).height(DOT);
        // The accent, as every dot is that marks something of the person's
        let look = |theme: &cosmic::Theme| widget::container::Style {
            background: Some(cosmic::iced::Color::from(theme.cosmic().accent_color()).into()),
            border: cosmic::iced::Border {
                radius: (DOT / 2.0).into(),
                ..Default::default()
            },
            ..Default::default()
        };
        widget::container(room)
            .class(cosmic::theme::Container::custom(look))
            .into()
    }
}

/// A section of a Settings page: a heading, and under it a card of items.
/// An item is a setting's row ([`rows`](Self::rows)) or any other part
/// ([`part`](Self::part)), in the order they are given.
///
/// It is a group of a list ([`Group`]), as it is on a Settings page, or a part
/// by itself, as it is in a panel: `.into()` makes either. In both it is named
/// by its id, and holds its card, named `card`, which holds each item under the
/// item's own name. Every item has the card's row kind: a row lays its stages
/// out in it, and any other part is framed in it, so every item has the same
/// edge from the card. A section by itself with no items is its heading alone.
///
/// **An item's box is the card's width**, whatever the item holds: every
/// item is told to grow, and is made in the card's row kind, whose inset
/// makes it as wide as it is given
/// ([`IntoPart::grows`](crate::view::IntoPart::grows)). A row's label takes
/// the room its control leaves. A part that is not a row is as wide as it
/// would be anywhere, where the inset ends or in the middle of what the
/// inset leaves if it is centred; the frame round it is the item, and is
/// the card's width however narrow the part. So what is said of an item's
/// box, the place a link scrolls to or a mark at its edge, is the same for
/// every item.
///
/// **The controls of its card stand in one line at the right**, where they are
/// beside their labels. A row of a shared setting has its chain after its
/// control ([`SettingRow::shared`]); so where any row of the section has one,
/// every other row keeps the room of a chain there. A row that a page's filter
/// hides counts too, so a search moves no control.
///
/// **Settings that belong to a setting** are items like any other, after it and
/// one indent in ([`inner`](Self::inner)). They are there while the setting is
/// open. On a page a search and "Show changed only" find them also while it is
/// closed, and show the setting they belong to over them.
///
/// **An item keeps its state by its id**, whatever it holds: when the
/// items before it come and go, it is given back what was in it (the
/// module's documentation, "Names").
pub struct SettingsSection<'a, Message> {
    id: Name,
    heading: Cow<'a, str>,
    icon: Option<icon::Handle>,
    items: Vec<Item<'a, Message>>,
    words: SearchWords,
    highlighted: Option<Name>,
}

/// An item of a section, which is known by its id.
struct Item<'a, Message> {
    id: Name,
    holds: Holds<'a, Message>,
    /// Whether it belongs to the setting before it, and is there while that one
    /// is open ([`SettingsSection::inner`]).
    belongs: Belongs,
    /// Whether it is not shown: a page's filter hides it, or it belongs to a
    /// setting that is closed ([`filter`]).
    is_hidden: bool,
}

/// What an item belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Belongs {
    /// Its section.
    Section,
    /// The setting before it, which shows what belongs to it while it is
    /// `open`.
    Setting { open: bool },
}

impl Belongs {
    /// Whether an item that belongs to this is shown where nothing asks for it
    /// by itself.
    fn is_shown(self) -> bool {
        match self {
            Self::Section => true,
            Self::Setting { open } => open,
        }
    }
}

/// What an item is.
enum Holds<'a, Message> {
    /// A setting, which says itself what it is found by.
    Row(Box<SettingRow<'a, Message>>),
    /// Any other part, and the words it is found by.
    Other {
        found_by: Vec<Cow<'a, str>>,
        part: Box<Part<'a, Message>>,
    },
}

impl<'a, Message: 'static> Holds<'a, Message> {
    /// Whether it is a setting whose row has a chain.
    fn has_a_chain(&self) -> bool {
        matches!(self, Self::Row(row) if row.shared.is_some())
    }

    /// The item's part, in the card's row kind, and one indent in where it
    /// `belongs` to a setting. A row with no chain keeps the room of one where
    /// its card `has_a_chain`.
    fn into_part(self, belongs: Belongs, has_a_chain: bool) -> Part<'a, Message> {
        let part = match self {
            Self::Row(row) => {
                let is_set_in = matches!(belongs, Belongs::Setting { .. });
                let card = InItsCard {
                    has_a_chain,
                    is_set_in,
                };
                row.in_place(Place::Card, card)
            }
            Self::Other { part, .. } => frame(Kind::SettingRow, *part),
        };
        match belongs {
            Belongs::Section => part,
            Belongs::Setting { .. } => frame(Kind::Indented, part.grows()),
        }
    }
}

impl<'a, Message: 'static> SettingsSection<'a, Message> {
    /// A section named `id`, headed `heading`, with no items yet. The id
    /// is the section's name in the view: what a link goes to, and the
    /// first step of its items' name paths.
    pub fn new(id: impl Into<Name>, heading: impl Into<Cow<'a, str>>) -> Self {
        Self {
            id: id.into(),
            heading: heading.into(),
            icon: None,
            items: Vec::new(),
            words: SearchWords::default(),
            highlighted: None,
        }
    }

    /// With `icon` on its entry in a page's navigation.
    pub fn icon(mut self, icon: impl Into<icon::Handle>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// With `words` marked in its heading: the words of the search that found
    /// it. A row marks them in its own label, and is told them where the page
    /// filters its sections (`SettingsSection::filtered`).
    pub(crate) fn marking(mut self, words: &SearchWords) -> Self {
        self.words = words.clone();
        self
    }

    /// With the item named `name` highlighted, or none: the one a link went
    /// to. The card lays a wash over the whole of the item's box, to the
    /// card's sides and round its corners, and nothing moves. A name that no
    /// item of this section has highlights nothing, so a page may tell every
    /// section the one name.
    pub(crate) fn highlighted(mut self, name: Option<Name>) -> Self {
        self.highlighted = name;
        self
    }

    /// With each of `rows` as the next item, each named by its setting:
    /// the id given with it.
    pub fn rows<N: Into<Name>>(
        self,
        rows: impl IntoIterator<Item = (N, SettingRow<'a, Message>)>,
    ) -> Self {
        self.rows_that_belong(Belongs::Section, rows)
    }

    /// With each of `rows` as the next item, as [`rows`](Self::rows) has them,
    /// each a setting that belongs to the one before them: the finer sizes
    /// after the size, say. They stand one indent in, and are there while
    /// `open`, which that setting's control turns
    /// ([`Disclosure`](crate::view::Disclosure)).
    ///
    /// They are given always, open or not. So on a page a search finds one, and
    /// so does "Show changed only", also while the others are not shown, with
    /// the setting they belong to over it.
    ///
    /// **Open is the application's to say**, also for a link: nothing is sent
    /// for it. An application that goes to an inner setting opens the setting
    /// it belongs to in the same `update` ([`State::open_at`]); if it does not,
    /// the link goes nowhere.
    ///
    /// ```
    /// use household_widgets::settings::{SettingRow, SettingsSection};
    /// use household_widgets::view::{Disclosure, DisclosureWords, Switch};
    ///
    /// #[derive(Clone)]
    /// enum Message {
    ///     ShowBells(bool),
    ///     Fog(bool),
    /// }
    ///
    /// fn harbour<'a>(
    ///     open: bool,
    ///     fog: bool,
    ///     words: &DisclosureWords,
    /// ) -> SettingsSection<'a, Message> {
    ///     let more = Disclosure::new(open, Message::ShowBells, words);
    ///     let fog = Switch::new(fog, Message::Fog);
    ///     SettingsSection::new("harbour", "Harbour")
    ///         .rows([("bells", SettingRow::new("Bells", more))])
    ///         .inner(open, [("fog", SettingRow::new("Ring in a fog", fog))])
    /// }
    /// ```
    pub fn inner<N: Into<Name>>(
        self,
        open: bool,
        rows: impl IntoIterator<Item = (N, SettingRow<'a, Message>)>,
    ) -> Self {
        self.rows_that_belong(Belongs::Setting { open }, rows)
    }

    fn rows_that_belong<N: Into<Name>>(
        mut self,
        belongs: Belongs,
        rows: impl IntoIterator<Item = (N, SettingRow<'a, Message>)>,
    ) -> Self {
        self.items.extend(rows.into_iter().map(|(id, row)| Item {
            id: id.into(),
            holds: Holds::Row(Box::new(row)),
            belongs,
            is_hidden: !belongs.is_shown(),
        }));
        self
    }

    /// With `part` as the next item, named `id`: a part that is not a
    /// setting's row. A search finds it by `found_by` and the section's
    /// heading: with no words, by the heading alone. Nothing is marked in it.
    pub fn part<W: Into<Cow<'a, str>>>(
        mut self,
        id: impl Into<Name>,
        found_by: impl IntoIterator<Item = W>,
        part: impl Into<Part<'a, Message>>,
    ) -> Self {
        self.items.push(Item {
            id: id.into(),
            holds: Holds::Other {
                found_by: found_by.into_iter().map(Into::into).collect(),
                part: Box::new(part.into()),
            },
            belongs: Belongs::Section,
            is_hidden: false,
        });
        self
    }
}

/// The section as a group of a list, its items under their own ids as keys.
impl<'a, Message: 'static> From<SettingsSection<'a, Message>> for Group<'a, Message> {
    fn from(section: SettingsSection<'a, Message>) -> Self {
        let heading = Text::new(TextStyle::SectionHeading, section.heading);
        let has_a_chain = section.items.iter().any(|item| item.holds.has_a_chain());
        Group::new(Kind::SettingsSection, section.id)
            .heading(heading.marking(&section.words))
            .framed(Kind::SettingsCard, "card")
            .highlighted(section.highlighted)
            .items_where(
                section.items,
                |item| item.id.clone(),
                |item| !item.is_hidden,
                move |item| item.holds.into_part(item.belongs, has_a_chain),
            )
    }
}

/// The section as a part by itself.
impl<'a, Message: 'static> From<SettingsSection<'a, Message>> for Part<'a, Message> {
    fn from(section: SettingsSection<'a, Message>) -> Self {
        Group::from(section).alone()
    }
}

#[cfg(test)]
#[path = "settings_belongs_tests.rs"]
mod belongs_tests;
#[cfg(test)]
#[path = "settings_shared_tests.rs"]
pub(crate) mod shared_tests;
#[cfg(test)]
#[path = "settings_tests.rs"]
pub(crate) mod tests;
