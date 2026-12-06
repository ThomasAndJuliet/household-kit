// SPDX-License-Identifier: GPL-3.0-only

//! The household apps' shared libcosmic widgets: "use shared code as shared
//! UI component code to prevent having to maintain multiple versions of the
//! same code and having inconsistent UI" (Juliet, 24 Oct).
//!
//! - [`switch()`], [`switch_maybe`], [`toggler()`] and [`SwitchItem`]:
//!   libcosmic's switch in the muted accent (household rule 6).
//! - [`muted_colours`]: the muted accent of a theme, and what goes on it.
//! - [`text_box`]: a text box that does what a text box does: [`TextBox`],
//!   iced's text and caret with an undo history, its standard keys and
//!   Shift+click, and its selection drawn dimmed while unfocused.
//! - [`short_text_box`]: the one-line text box, [`ShortTextBox`] and its
//!   widget, sharing the text box's history, steps and keys.
//! - [`button`]: the one button every look is, [`Button`]: Primary,
//!   Secondary, Tertiary, Destructive, TertiaryDestructive, Icon and Plain
//!   differ only in paint and side inset; height, width in its largest
//!   state, the compact square, washes, fade, keyboard-target outline and
//!   tooltip are shared.
//! - [`split_button`]: [`SplitButton`], a button's action joined to a menu
//!   opener in one pill of the same look.
//! - [`spacing`]: the padding system: each container has a kind, and the
//!   kind decides its inset and the gap between its children, in COSMIC's
//!   density-following steps. The widgets here use no pixel values for layout.
//! - [`dropdown`]: a dropdown whose list is the window's one menu chain.
//! - [`outlined_list`]: rows in a form field with empty content and an error outline.
//! - [`scroll_list`]: a scrollable list of boxes, optionally virtualised,
//!   keeping the reader's place.
//! - [`segmented_control`]: native single-choice controls in the household style.
//! - [`tab_strip`]: the user-content tab strip (tabs the user opens and
//!   closes), distinct from the fixed-section [`tabs`].
//! - [`busy`]: the busy mark, libcosmic's spinner and indeterminate bar
//!   moving in steps of ten a second, still while their window is behind
//!   others.
//! - [`frames`]: which frames a window draws, the frame policy its window
//!   owner applies: busy marks held while the window is behind others,
//!   nothing while it is hidden; and its one record of whether it is in
//!   front and whether it is hidden.
//! - `content` (feature `content`): the content boxes, inline text and
//!   formulas from household-kit's content model.
//!
//! Plain colour maths stays in household-kit's `household-tones`; this
//! crate turns it into libcosmic's types.

#[macro_use]
mod forward;
pub mod busy;
pub mod button;
#[cfg(feature = "content")]
pub mod content;
pub mod dropdown;
pub mod focus_regions;
pub mod form;
pub mod frames;
#[doc(hidden)]
pub mod history;
pub mod hover_card;
mod kept;
mod keyboard_target;
pub mod layout;
mod level;
pub mod list_navigation;
pub mod look;
pub mod menu;
pub mod menu_bar;
pub mod menu_parts;
pub mod menu_surface;
pub mod navigation_style;
pub mod outlined_list;
pub mod panel_divider;
pub mod panel_header;
pub mod panel_layout;
pub mod panel_resize;
pub mod panel_state;
pub mod popup;
mod scroll;
pub mod scroll_intent;
pub mod scroll_list;
pub mod segmented_control;
pub mod short_text_box;
pub mod spacing;
pub mod split_button;
mod switch;
pub mod tab_strip;
pub mod tabs;

pub mod text_box;
pub mod text_menu;
mod tooltip;
pub mod window;

pub use button::{Button, ButtonLook, button_height};
pub use history::{Turn, Undoable};
pub use level::{LEVEL_CAP, Level};
pub use look::Look;
pub use scroll::horizontal_scroll;
pub use short_text_box::{PasswordBox, ShortTextBox};
pub use split_button::SplitButton;
pub use switch::{SwitchItem, Toggler, muted_colours, switch, switch_maybe, toggler};
pub use text_box::TextBox;
pub use text_menu::{TextMenu, TextMenuHistory, TextMenuWords, text_menu};
pub(crate) use tooltip::native_tooltip;
pub use tooltip::{
    TIP_WIDTH, Tip, link_tooltip, tip_bubble, tip_padding, tooltip_at, tooltip_unless,
    tooltip_when_cut, tooltip_with,
};

#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod menu_fixture_tests;
#[cfg(test)]
mod menu_parts_tests;
#[cfg(test)]
mod panel_fixture_tests;
#[cfg(test)]
mod short_text_box_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
pub(crate) mod test_fonts;
#[cfg(test)]
mod text_box_tests;

/// The common menu and hover-card surface.
pub mod popup_surface;
