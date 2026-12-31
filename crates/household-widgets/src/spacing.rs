// SPDX-License-Identifier: GPL-3.0-only

//! The household padding system: the one table of space.
//!
//! # How it is meant to work
//!
//! No space is a number of its own where it is used. There are few choices, so
//! that there are few to get wrong, and what holds things makes more of them
//! than what is held. A gap is between two things, and not after each.
//!
//! - **Children set no space.** A control, a line of text or an icon reports
//!   the size of its content and nothing else: no padding, no margin.
//! - **A container has a [`Kind`], and the kind decides the space.** It gives
//!   the container's [`inset`](Kind::inset) (the space between its edge and
//!   its children) and its [`gap`](Kind::gap) (the space *between* its
//!   children). A developer's only spacing choice is the kind.
//! - **Gaps go between neighbours.** n children have n - 1 gaps, never one
//!   after the last: iced's `spacing` already works so, and a container that
//!   draws its own gaps must too. The space around all the children is the
//!   inset.
//! - **There is one scale, and it is here.** A space is one of six steps,
//!   in pixels: [`SPACE_XXXS`] 4, [`SPACE_XXS`] 8, [`SPACE_XS`] 12,
//!   [`SPACE_S`] 16, [`SPACE_M`] 24 and [`SPACE_L`] 32. They are named as
//!   the design library names its variables (`space/xxxs` ... `space/l`),
//!   and like those each has one value. A tighter place or a roomier one
//!   is another kind of container, never a mode: the household apps have
//!   no density setting (27 Nov 2026), and the desktop's Density
//!   setting (Compact, Standard, Spacious) changes nothing that is laid
//!   out from this module. The values are the ones COSMIC's own steps
//!   have at Standard, so a household app beside a COSMIC one at Standard
//!   is spaced as it is.
//! - **Nothing in the kit asks the theme for a space.** A kind's inset and
//!   gap, and a step read on its own, are the constants of this module;
//!   the toolkit's `cosmic::theme::spacing()`, its `Spacing` and its
//!   `Density` are refused in this crate by Clippy (`clippy.toml`). A
//!   widget of the toolkit's that the kit still holds takes the desktop's
//!   steps inside itself, and the kit does not work round that: such a
//!   widget is spaced by the desktop's setting until the kit has its own.
//!   One place reads the theme's steps, and spaces nothing by them: the
//!   sizes kept between layouts are kept under them, so that no size of
//!   such a widget outlasts a change of the setting (`layout_answers.rs`,
//!   `surroundings`).
//!
//! The table is a draft (household rule 24c).
//!
//! | Kind | Inset | Gap |
//! |---|---|---|
//! | [`Page`](Kind::Page) | `SPACE_M` at the sides | `SPACE_M` between sections |
//! | [`Card`](Kind::Card) | `SPACE_S` | `SPACE_M` |
//! | [`InputCard`](Kind::InputCard) | `SPACE_XS` | `SPACE_XS` |
//! | [`InformationCard`](Kind::InformationCard) | `SPACE_XS` above and below, `SPACE_S` at the sides | `SPACE_XXXS` |
//! | [`Popup`](Kind::Popup) | `SPACE_XXXS` above and below, the surface's 1 px border at the sides | none between rows |
//! | [`Dialog`](Kind::Dialog) | `SPACE_S` | `SPACE_XS` |
//! | [`LowDialog`](Kind::LowDialog) | `SPACE_XXS` | `SPACE_XXS` |
//! | [`Toast`](Kind::Toast) | `SPACE_XXS` above and below, `SPACE_S` at the sides | `SPACE_XXS` |
//! | [`Notice`](Kind::Notice) | `SPACE_XXS` above and below, `SPACE_XS` at the sides | `SPACE_XXS` |
//! | [`DenseRow`](Kind::DenseRow) | none above and below, `SPACE_XXS` at the sides; at least a control high (text keeps `SPACE_XXXS` above and below) | `SPACE_XXS` |
//! | [`ListRow`](Kind::ListRow) | `SPACE_XXS` / `SPACE_XS` | `SPACE_XXS` |
//! | [`MenuRow`](Kind::MenuRow) | half a control's room about its line above and below (6); `SPACE_XXS` at the sides | `SPACE_XXS` |
//! | [`GroupRelated`](Kind::GroupRelated) | none | `SPACE_XS` |
//! | [`GroupSeparate`](Kind::GroupSeparate) | none | `SPACE_M` |
//! | [`Toolbar`](Kind::Toolbar) | `SPACE_XXS` | 0: its buttons touch |
//! | [`Tab`](Kind::Tab) | `SPACE_S` at the sides (a close control is nested: it sits one gap from the end) | `SPACE_XXS` |
//! | [`Header`](Kind::Header) | `SPACE_XS`; at least a control and that inset high | `SPACE_XXS` |
//! | [`Panel`](Kind::Panel) | `SPACE_XS` | `SPACE_XS` |
//! | [`SettingsSection`](Kind::SettingsSection) | none | `SPACE_XXS` between the heading and the card |
//! | [`SettingsCard`](Kind::SettingsCard) | none: its items run to its sides | a line's width (1), drawn as a line |
//! | [`SettingRow`](Kind::SettingRow) | `SPACE_XXS` above and below, `SPACE_M` at the sides; at least a control and that inset high | `SPACE_XXS` |
//! | [`PanelSettingRow`](Kind::PanelSettingRow) | `SPACE_XXS`; at least a control and that inset high | `SPACE_XXS` |
//! | [`RowList`](Kind::RowList) | none | `SPACE_XXXS` |
//! | [`Sample`](Kind::Sample) | `SPACE_XXS` above and below, `SPACE_XS` at the sides | `SPACE_XXS` |
//! | [`Indented`](Kind::Indented) | `SPACE_M` at the start | `SPACE_XXXS` |
//! | [`SettingUnder`](Kind::SettingUnder) | `SPACE_XXS` below, `SPACE_M` at the sides | `SPACE_XXXS` |
//! | [`PanelSettingUnder`](Kind::PanelSettingUnder) | `SPACE_XXS` below and at the sides | `SPACE_XXXS` |
//!
//! **Surfaces.** Six kinds paint their box, and the paint is a value in
//! this table too ([`Kind::surface`], `surface`): a container of the kind
//! draws it, and no application styles a container to make one.
//!
//! | Kind | Fill | Corners | Lines in its gaps |
//! |---|---|---|---|
//! | [`Page`](Kind::Page) | the household's page tone | square | none |
//! | [`SettingsCard`](Kind::SettingsCard) | the household's card tone | small | the theme's divider |
//! | [`Card`](Kind::Card) | the household's card tone | small | none |
//! | [`Popup`](Kind::Popup), [`Dialog`](Kind::Dialog), [`LowDialog`](Kind::LowDialog) | COSMIC's own for a component | small | none |
//!
//! A pop-up is raised: it has a border, and a shadow for which what places
//! it keeps room ([`Raised`](crate::surface::Raised)). The others draw no
//! border; a box that carries a meaning has its tinted fill and contour from
//! [`surface::of_meaning`](crate::surface::of_meaning). No other kind has a surface: what the other
//! boxes paint changes with the pointer, the keys or the window's focus,
//! and belongs to the component that has that state.
//!
//! The least height of a header and of a setting's row is said as that sum
//! and never as a number ([`Kind::least_height`]): [`control_height`] and the
//! kind's inset above and below. A header is 56 at an interface size of 14.
//! A setting's row is 48 at an interface size of 14, 50 at 16 and 52 at 18. A
//! row of one line with a switch in it, which is lower than a control, is
//! as high as a row with a dropdown.
//!
//! # Heights follow the line
//!
//! The height of a control is not a step of the scale. It is derived from the
//! line of the interface's text, L (the line of the `Interface` style at the
//! interface size in force), in two heights (27 Nov 2026, the design's "Heights
//! and bounds"):
//!
//! - [`control_height`], L + 12: an action button, a split button, a
//!   single-line text box, a dropdown's trigger, a menu's row, a menu
//!   bar's title, a tab of the tab strip;
//! - [`toggle_height`], L + 6: a switch, a segmented control, a radio
//!   button, a chip.
//!
//! So 32 and 26 at the default size of 14, 34 and 28 at 16, 36 and 30 at
//! 18. This replaces the two fixed heights there were before, `space_l`
//! for a control and, for a toggle, the 26 of 22 Nov 2026 (chosen after
//! comparing 24 and 26): the later decision gives the same numbers at 14 and
//! says where they come from. What has such a height asks one of the two
//! functions and keeps no number; what does not yet is in the type module's
//! list (`text_style.rs`, "Heights that do not follow the line"). A menu's row
//! is a control high because its inset above and below is half the control's
//! room about its line (6 at every size), so a row of one line is L + 12 and a
//! second line adds its own height.
//!
//! # What is not a kind
//!
//! Every **control** (a button, a dropdown's trigger, a menu bar's title, an
//! overflow button) is [`control_height`] tall with its content centred, and
//! sets no vertical padding at all; a control's side room belongs to its look
//! ([`ButtonLook::inset`](crate::button::ButtonLook::inset)). Those are not
//! containers, so a developer is never asked to choose a kind for them. The
//! kinds above are the *containers*, the only thing a developer chooses
//! between. What a container does inside itself (the frame an open folder
//! draws inside a menu, a close control inside a tab) is the container's own
//! detail, derived from its steps.
//!
//! # Borders take no room
//!
//! A border is drawn inside the box, as iced has it, because that makes the
//! measurements predictable (21 Nov 2026).
//!
//! - **A border is part of its box.** It is drawn inside the box's edge and
//!   never takes layout room: a box is the same size with or without a
//!   border, and whatever the border's width. Nothing is drawn outside a
//!   box, so no parent keeps room for a focus ring or a thicker line.
//! - **An inset is measured from the box's outer edge** and is at least the
//!   thickest border that box ever draws, so a border that thickens with
//!   state (a selected content block's 2 px, a focused text box's 2 px, a
//!   menu's frame's 2 px) never moves its content. The space between border
//!   and content is the inset minus the border. Code never adds a border's
//!   width to a padding or a size; where a widget needs the border's width it
//!   asks for the *thickest* ([`Look::thickest_border`](crate::look::Look::thickest_border),
//!   [`ButtonLook::thickest_border`](crate::button::ButtonLook::thickest_border))
//!   and takes the larger of that and the kind's inset.
//! - **Boxes joined with no gap** (a segmented bar's parts, a split
//!   button's, table cells) do not each draw an outer border: their parent
//!   draws one outline round the group inside its own edge, and any lines
//!   between them ([`crate::segmented_control`], [`crate::split_button`]).
//! - **Focus is drawn on the box's own border**, inside its edge: focus
//!   changes an outline the component already has (rule 6a). A button's
//!   keyboard-target outline is on the button's edge ([`crate::keyboard_target`]); a menu row's keyboard
//!   outline is 1 px inside the row's bounds; a navigation entry's double
//!   outline on a dark fill is both strokes inside the edge
//!   ([`crate::navigation_style`]).
//!
//! # Example
//!
//! ```
//! use household_widgets::spacing::{Kind, SPACE_S, control_height, toggle_height};
//!
//! // A card is padded `SPACE_S` all round, with `SPACE_M` between sections
//! assert_eq!(Kind::Card.inset().left, SPACE_S);
//! assert_eq!(Kind::Card.gap(), 24.0);
//! // A menu row has 6 above and below its lines
//! assert_eq!(Kind::MenuRow.inset().top, 6.0);
//!
//! // The two heights at the default interface size
//! assert_eq!(control_height(), 32.0);
//! assert_eq!(toggle_height(), 26.0);
//! ```

use crate::surface::{Corners, Raised, Surface};
use crate::text_style::TextStyle;
use cosmic::iced::Padding;

/// The smallest step of the scale (the module's documentation, "There is
/// one scale"): the gap under a label's text, a popup's room above and
/// below its rows
pub const SPACE_XXXS: f32 = 4.0;
/// What parts an icon from the mark beside it: less than any step, so that the
/// two are seen as one thing. No container has it
pub(crate) const HAIRLINE: f32 = 2.0;
/// The step between an icon and its text, and between the parts of a row
pub const SPACE_XXS: f32 = 8.0;
/// The step between actions that belong together, and round a panel
pub const SPACE_XS: f32 = 12.0;
/// The step at each side of a labelled control's content, and round a card
pub const SPACE_S: f32 = 16.0;
/// The step between things that are not related: sections, groups, a
/// page's sides
pub const SPACE_M: f32 = 24.0;
/// The largest step the kit uses
pub const SPACE_L: f32 = 32.0;

/// What a container is for, which decides its inset and its gap (see the
/// module's table)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A window's content area: one column of sections
    Page,
    /// A framed block of related content
    Card,
    /// The composer: a rounded box the user types into
    InputCard,
    /// A plain-text tooltip (rule 16a)
    InformationCard,
    /// A menu or popup's frame: rows run to its sides
    Popup,
    /// A dialog: its title, its words and its actions
    /// ([`view::Dialog`](crate::view::Dialog), which chooses it)
    Dialog,
    /// A dialog in a window that is too low for the room a [`Kind::Dialog`] has
    LowDialog,
    /// A toast: its words and what can be done with it (`crate::toasts`). Its surface is
    /// not the kind's, as it can have a meaning
    Toast,
    /// An emphasised status notice banner ([`view::Notice`](crate::view::Notice)):
    /// `SPACE_XXS` above and below, `SPACE_XS` at the sides. Its surface is not
    /// the kind's, as it depends on its meaning and on the ground it lies on
    /// ([`surface::of_meaning`](crate::surface::of_meaning))
    Notice,
    /// A row in a panel or list: none above and below, `SPACE_XXS` at the
    /// sides, and at least [`control_height`] high. A control `control_height`
    /// tall fills the row's height from edge to edge; the row's text block
    /// keeps `SPACE_XXXS` above and below itself
    DenseRow,
    /// A row in a content list
    ListRow,
    /// A row in a menu. Above and below its lines is half the room a
    /// control has about its line (6), at every interface size,
    /// so a row of one line of the `Interface` style is a control high
    /// ([`control_height`]) and a row with a second line is higher by that
    /// line
    MenuRow,
    /// Actions in a form or dialog that belong together (Cancel · Save,
    /// Use default · Change… · Open): `SPACE_XS` apart (rule 24a)
    GroupRelated,
    /// Groups that are not related (when in doubt, they are not): `SPACE_M`
    /// apart. Also the gap between the groups of a toolbar
    GroupSeparate,
    /// A bar or list of controls (not a form): the composer's tools and
    /// choices, a header's buttons, the actions over a block or figure.
    /// Its buttons touch, so their hover washes meet with no dead strip
    /// between them, as in COSMIC's panel; the space between their
    /// contents is each button's own side inset (21 Nov 2026), as is
    /// usual for controls that are not a form's. Groups within a
    /// toolbar are [`Kind::GroupSeparate`] apart
    Toolbar,
    /// A tab's content
    Tab,
    /// The header of a page or of a panel: its title and its controls. A part
    /// of this kind is at least a control and the inset high
    /// ([`Kind::least_height`]), so that a page's header with a title alone is
    /// as high as one with a button
    Header,
    /// A panel: a side list of conversations, a sidebar. The design's
    /// fourteenth kind: `SPACE_XS` all round and between
    Panel,
    /// A section of a Settings page: its heading, then its card. No
    /// inset, and `SPACE_XXS` between the two
    SettingsSection,
    /// The card of a section of a Settings page: its items one under
    /// another, each running to the card's sides, with a line between
    /// them. The line is the card's gap, a line's width, and the card
    /// draws it: no divider is a part of a view. No inset, so it draws no
    /// border
    SettingsCard,
    /// A setting's row in a card: its label and its control, `SPACE_XXS`
    /// apart, `SPACE_XXS` above and below them and `SPACE_M` at the
    /// sides, and at least a control and that inset high
    /// ([`Kind::least_height`]). What holds the row says that it is this
    /// kind, and no application chooses it
    SettingRow,
    /// A setting's row in a panel, where a card's side room would leave
    /// the label too little: as [`Kind::SettingRow`] with `SPACE_XXS` at
    /// the sides too
    PanelSettingRow,
    /// What holds rows that each have a wash of their own (the entries of
    /// a navigation list, the rows of a list of conversations): no inset,
    /// and `SPACE_XXXS` between the rows, so that two washes never touch
    RowList,
    /// The ground that a sample of content stands on, in a colour of the
    /// content's own ([`on_ground`](crate::view::on_ground))
    Sample,
    /// A field of a form ([`view::Field`](crate::view::Field)): its label beside its control,
    /// `SPACE_S` apart, and no inset. It is at least a control high, so that a label and a
    /// lower control, a switch, are on one line
    Field,
    /// What belongs to the thing over it and is set in under it: one indent,
    /// `SPACE_M`, at its start and no other inset. The settings that a setting
    /// discloses
    Indented,
    /// What stands under a setting's row in a card and belongs to the setting
    /// (a list of folders): the row's room at the sides and below, and none
    /// above, where the row has its own
    SettingUnder,
    /// The same in a panel, with the room at the sides that a row has there
    PanelSettingUnder,
}

/// The width of the line a card draws between its items
/// ([`Kind::SettingsCard`]). It is the card's gap, and it is not a step of
/// the scale: a line is drawn a pixel wide, as a border is, and the gap is
/// exactly what the line takes.
const LINE_WIDTH: f32 = 1.0;

impl Kind {
    /// The space between the container's edge and its children
    pub fn inset(self) -> Padding {
        match self {
            Self::Page => Padding::from([0.0, SPACE_M]),
            Self::Card | Self::Dialog => Padding::new(SPACE_S),
            Self::InputCard | Self::Header | Self::Panel => Padding::new(SPACE_XS),
            Self::InformationCard => Padding::from([SPACE_XS, SPACE_S]),
            Self::Toast => Padding::from([SPACE_XXS, SPACE_S]),
            Self::Popup => Padding::from([SPACE_XXXS, Raised::POPUP.border]),
            Self::Toolbar | Self::LowDialog => Padding::new(SPACE_XXS),
            Self::DenseRow => Padding::from([0.0, SPACE_XXS]),
            Self::ListRow | Self::Notice | Self::Sample => Padding::from([SPACE_XXS, SPACE_XS]),
            Self::MenuRow => Padding::from([control_line_inset(), SPACE_XXS]),
            Self::GroupRelated
            | Self::GroupSeparate
            | Self::SettingsSection
            | Self::SettingsCard
            | Self::Field
            | Self::RowList => Padding::ZERO,
            Self::Tab => Padding::from([0.0, SPACE_S]),
            Self::SettingRow => Padding::from([SPACE_XXS, SPACE_M]),
            Self::PanelSettingRow => Padding::new(SPACE_XXS),
            Self::Indented => Padding::ZERO.left(SPACE_M),
            Self::SettingUnder => Self::SettingRow.inset().top(0.0),
            Self::PanelSettingUnder => Self::PanelSettingRow.inset().top(0.0),
        }
    }

    /// The space between the container's children: between neighbours,
    /// never after the last
    pub fn gap(self) -> f32 {
        match self {
            Self::Page | Self::Card | Self::GroupSeparate => SPACE_M,
            Self::InputCard | Self::Dialog | Self::GroupRelated | Self::Panel => SPACE_XS,
            Self::Toolbar => 0.0,
            Self::InformationCard
            | Self::RowList
            | Self::Indented
            | Self::SettingUnder
            | Self::PanelSettingUnder => SPACE_XXXS,
            Self::LowDialog
            | Self::Toast
            | Self::Notice
            | Self::DenseRow
            | Self::ListRow
            | Self::Sample
            | Self::MenuRow
            | Self::Tab
            | Self::Header
            | Self::SettingsSection
            | Self::SettingRow
            | Self::PanelSettingRow => SPACE_XXS,
            Self::Popup => 0.0,
            Self::Field => SPACE_S,
            Self::SettingsCard => LINE_WIDTH,
        }
    }

    /// What a container of this kind paints in its own box, where the
    /// kind has a surface (`surface`): its fill, its corners, whether
    /// a line is drawn in each gap between its parts and whether it is
    /// raised. None for a kind
    /// whose box is not painted by its kind: a group, a row, and every
    /// box whose paint answers the pointer, the keys or the window's
    /// focus, which the component with that state draws (an information
    /// card, the composer's box, a header).
    ///
    /// A kind whose surface draws lines has no inset and no least height.
    /// The lines are drawn in the gaps between the kind's parts by the
    /// box that holds those parts, and that box is the kind's own only
    /// where nothing of the kind goes round it: an inset or a least
    /// height is a frame round the parts, whose box paints the fill and
    /// has no gap to draw a line in. A test holds it for every kind
    /// (`view::surface_tests`).
    pub fn surface(self) -> Option<Surface> {
        match self {
            Self::Page => Some(Surface {
                fill: household_tones::Surface::Page,
                corners: Corners::Square,
                lines: false,
                raised: None,
            }),
            Self::SettingsCard => Some(Surface {
                fill: household_tones::Surface::Card,
                corners: Corners::Small,
                lines: true,
                raised: None,
            }),
            Self::Card => Some(Surface {
                fill: household_tones::Surface::Card,
                corners: Corners::Small,
                lines: false,
                raised: None,
            }),
            Self::Popup | Self::Dialog | Self::LowDialog => Some(Surface::POPUP),
            Self::InputCard
            | Self::InformationCard
            | Self::Toast
            | Self::Notice
            | Self::DenseRow
            | Self::ListRow
            | Self::MenuRow
            | Self::GroupRelated
            | Self::GroupSeparate
            | Self::Toolbar
            | Self::Tab
            | Self::Header
            | Self::Panel
            | Self::SettingsSection
            | Self::SettingRow
            | Self::PanelSettingRow
            | Self::RowList
            | Self::Sample
            | Self::Field
            | Self::Indented
            | Self::SettingUnder
            | Self::PanelSettingUnder => None,
        }
    }

    /// The least height of a container of this kind, where the kind says
    /// one: a header and a setting's row are never lower than a control with
    /// their inset above and below it, whatever they hold. So a page's
    /// header is one height with a way back and without. And a row of one
    /// line with a switch in it, which is a toggle high and not a control, is
    /// as high as a row with a dropdown, and the rows of a card of
    /// one-line settings are one height. A form's field is the same. It is read when a view is built,
    /// as [`control_height`] is. None for every other kind, which is as
    /// high as its parts and its inset.
    ///
    /// The least height is the height of the frame that gives the kind
    /// its inset (`household_layout::Frame`), which holds parts that need
    /// less in the middle of it. In everything else, a container of such a
    /// kind is as one of a kind with an inset and no least height.
    pub fn least_height(self) -> Option<f32> {
        match self {
            Self::Header | Self::SettingRow | Self::PanelSettingRow => {
                let inset = self.inset();
                Some(inset.top + control_height() + inset.bottom)
            }
            Self::Field | Self::DenseRow => Some(control_height()),
            Self::Page
            | Self::Card
            | Self::InputCard
            | Self::InformationCard
            | Self::Popup
            | Self::Dialog
            | Self::LowDialog
            | Self::Toast
            | Self::Notice
            | Self::ListRow
            | Self::MenuRow
            | Self::GroupRelated
            | Self::GroupSeparate
            | Self::Toolbar
            | Self::Tab
            | Self::Panel
            | Self::SettingsSection
            | Self::SettingsCard
            | Self::RowList
            | Self::Sample
            | Self::Indented
            | Self::SettingUnder
            | Self::PanelSettingUnder => None,
        }
    }
}

/// The room a control has about the line of its text, above and below
/// together
const CONTROL_ROOM: f32 = 12.0;

/// What a control that is laid out as its line in an inset has above the
/// line and below it (a menu's row, a one-line text box): half the
/// control's room, so that it is a control high
pub(crate) fn control_line_inset() -> f32 {
    CONTROL_ROOM / 2.0
}

/// The room a toggle has about the line of its text, above and below
/// together
const TOGGLE_ROOM: f32 = 6.0;

/// The height of every control: the line of the `Interface` style at the
/// interface size in force, and 12 (the module's documentation, "Heights
/// follow the line"). It is read when a view is built, as a style is
pub fn control_height() -> f32 {
    TextStyle::Interface.line() + CONTROL_ROOM
}

/// The height of every toggle: the segmented control (its bar and each
/// part), the switch (twice as wide as it is high) and any check box or
/// radio button the kit draws. The line of the `Interface` style at the
/// interface size in force, and 6
pub fn toggle_height() -> f32 {
    TextStyle::Interface.line() + TOGGLE_ROOM
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
        Padding {
            top,
            right,
            bottom,
            left,
        }
    }

    /// The scale's six steps, and what the kinds make of them: the values
    /// the approved looks measure
    #[test]
    fn the_scale_and_the_kinds_give_the_approved_values() {
        assert_eq!(
            [SPACE_XXXS, SPACE_XXS, SPACE_XS, SPACE_S, SPACE_M, SPACE_L],
            [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]
        );
        assert_eq!(Kind::Page.inset(), pad(0.0, 24.0, 0.0, 24.0));
        assert_eq!(Kind::Card.inset(), pad(16.0, 16.0, 16.0, 16.0));
        assert_eq!(Kind::InformationCard.inset(), pad(12.0, 16.0, 12.0, 16.0));
        assert_eq!(Kind::Popup.inset(), pad(4.0, 1.0, 4.0, 1.0));
        assert_eq!(Kind::MenuRow.inset(), pad(6.0, 8.0, 6.0, 8.0));
        assert_eq!(Kind::Tab.inset(), pad(0.0, 16.0, 0.0, 16.0));
        assert_eq!(Kind::Panel.inset(), pad(12.0, 12.0, 12.0, 12.0));
        assert_eq!(Kind::Panel.gap(), 12.0);
        assert_eq!(Kind::GroupRelated.gap(), 12.0);
        assert_eq!(Kind::GroupSeparate.gap(), 24.0);
        // A toolbar's buttons touch: their washes meet (21 Nov)
        assert_eq!(Kind::Toolbar.gap(), 0.0);
    }

    /// The Settings kinds, as the drawing of the Settings page has them
    /// (`spec/view-settings.spec`): a label 24 from a card's side and 8
    /// from a panel's, a card 8 under its heading, a pixel between two
    /// rows of a card
    #[test]
    fn the_settings_kinds_have_the_drawn_spaces() {
        assert_eq!(Kind::SettingsSection.inset(), Padding::ZERO);
        assert_eq!(Kind::SettingsSection.gap(), 8.0);
        assert_eq!(Kind::SettingsCard.inset(), Padding::ZERO);
        assert_eq!(Kind::SettingsCard.gap(), 1.0);
        assert_eq!(Kind::SettingRow.inset(), pad(8.0, 24.0, 8.0, 24.0));
        assert_eq!(Kind::SettingRow.gap(), 8.0);
        assert_eq!(Kind::PanelSettingRow.inset(), pad(8.0, 8.0, 8.0, 8.0));
        assert_eq!(Kind::PanelSettingRow.gap(), 8.0);
        assert_eq!(Kind::RowList.inset(), Padding::ZERO);
        assert_eq!(Kind::RowList.gap(), 4.0);
    }

    /// A setting's row is at least a control and its inset high, at every
    /// interface size, in a card and in a panel, and so is a header; no
    /// other kind says a least height
    #[test]
    fn a_setting_row_is_at_least_a_control_and_its_inset_high() {
        use crate::view::InterfaceSize;
        for (size, least) in [
            (InterfaceSize::Fourteen, 48.0),
            (InterfaceSize::Sixteen, 50.0),
            (InterfaceSize::Eighteen, 52.0),
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            for kind in [Kind::SettingRow, Kind::PanelSettingRow] {
                assert_eq!(kind.least_height(), Some(least), "{kind:?} {size:?}");
                assert_eq!(
                    kind.least_height(),
                    Some(control_height() + kind.inset().top + kind.inset().bottom)
                );
            }
            // 12 above and below the control, where a row has 8
            assert_eq!(Kind::Header.least_height(), Some(least + 8.0));
            assert_eq!(Kind::DenseRow.inset(), pad(0.0, 8.0, 0.0, 8.0));
            assert_eq!(Kind::DenseRow.least_height(), Some(control_height()));
        }
        for kind in [Kind::ListRow, Kind::MenuRow, Kind::Card] {
            assert_eq!(kind.least_height(), None, "{kind:?}");
        }
        assert_eq!(Kind::SettingsCard.least_height(), None);
    }

    /// A box's border is drawn inside its edge and takes no layout room, so
    /// a container's inset must cover the thickest border its box draws
    #[test]
    fn insets_cover_the_thickest_border_of_their_box() {
        use crate::look::Look;
        let theme = cosmic::Theme::default();
        let least = |inset: Padding| inset.top.min(inset.right).min(inset.bottom).min(inset.left);
        // The popup surface: its 1 px border, in every side
        assert!(least(Kind::Popup.inset()) >= crate::popup_surface::BORDER);
        // The composer's box is the prominent look: 4 px when focused
        assert!(least(Kind::InputCard.inset()) >= Look::prominent().thickest_border(&theme));
        // Text boxes: 2 px focused, with no kind padding of their own
        assert_eq!(Look::normal().thickest_border(&theme), 2.0);
        assert_eq!(Look::prominent().thickest_border(&theme), 4.0);
        // The menu's inline frame draws that border inside an inset of its size
        assert_eq!(crate::menu_parts::frame_inset(), 2.0);
        for kind in [
            Kind::Card,
            Kind::InformationCard,
            Kind::Toolbar,
            Kind::Header,
        ] {
            assert!(
                least(kind.inset()) >= Look::normal().thickest_border(&theme),
                "{kind:?}"
            );
        }
    }

    /// The design's two heights at each interface size, the line and 12
    /// and the line and 6
    #[test]
    fn the_two_heights_follow_the_line() {
        use crate::view::InterfaceSize;
        for (size, control, toggle) in [
            (InterfaceSize::Fourteen, 32.0, 26.0),
            (InterfaceSize::Sixteen, 34.0, 28.0),
            (InterfaceSize::Eighteen, 36.0, 30.0),
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            assert_eq!(control_height(), control, "{size:?}");
            assert_eq!(toggle_height(), toggle, "{size:?}");
            assert_eq!(control_height(), TextStyle::Interface.line() + 12.0);
            assert_eq!(toggle_height(), TextStyle::Interface.line() + 6.0);
        }
    }

    /// A menu row has half a control's room above and below, at every
    /// interface size, so one line of the Interface style in it is a control
    /// high
    #[test]
    fn a_menu_row_of_one_line_is_a_control_high() {
        use crate::view::InterfaceSize;
        for size in InterfaceSize::ALL {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let inset = Kind::MenuRow.inset();
            assert_eq!((inset.top, inset.bottom), (6.0, 6.0), "{size:?}");
            assert_eq!(
                inset.top + TextStyle::Interface.line() + inset.bottom,
                control_height(),
                "{size:?}"
            );
        }
    }
}
