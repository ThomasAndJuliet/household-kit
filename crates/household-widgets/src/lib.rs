// SPDX-License-Identifier: GPL-3.0-only

//! The household apps' shared libcosmic widgets. They are here so that
//! there is one version of each to maintain, and so that the apps look and
//! behave alike.
//!
//! - [`view`]: what an app writes its windows and panes with: components,
//!   which are values, in rows, columns and scrollers whose kind decides
//!   their spaces, and a list of stages of which the first that fits is
//!   shown. Its [`list`](view::list()) is items in groups, in one column or
//!   two, that keeps the reader's place. [`layout`] is the module underneath, for the kit's own
//!   components and for callers that hand a component a `layout::Child`.
//!   A new screen is written with `view`. The widgets below that have a word
//!   there (the switch, the button, the segmented control, the lists, the
//!   tooltips, the menu surfaces) are public for the code that has not moved
//!   yet; the README lists them, and `clippy.toml` refuses them to a crate of
//!   new screens.
//! - [`switch()`] and [`toggler()`]: the switch, on in the muted accent
//!   (household rule 6).
//! - [`muted_colours`]: the muted accent of a theme, and what goes on it.
//! - [`text_box`]: a text box that does what a text box does: [`TextBox`],
//!   iced's text and caret with an undo history, its standard keys and
//!   Shift+click, and its selection drawn dimmed while unfocused.
//! - [`short_text_box`]: what is in a one-line box, [`ShortTextBox`],
//!   sharing the text box's history, steps and keys; [`view::TextEntry`]
//!   is the box.
//! - [`button`]: the one button every look is, [`Button`]: Primary,
//!   Secondary, Tertiary, Destructive, TertiaryDestructive, Icon and Plain
//!   differ only in paint and side inset; height, width in its largest
//!   state, the compact square, washes, fade, keyboard-target outline and
//!   tooltip are shared.
//! - [`split_button`]: [`SplitButton`], a button's action joined to a menu
//!   opener in one pill of the same look.
//! - [`spacing`]: the padding system: each container has a kind, and the
//!   kind decides its inset and the gap between its children, in the steps
//!   of the kit's one scale of space, which the module holds. The widgets
//!   here write no other pixel values for layout.
//! - [`surface`]: what a container of a kind paints in its own box (a
//!   card's tone, corners and lines; a page's tone), a value in the table
//!   of kinds that the part with the kind draws.
//! - [`settings`]: the Settings components as parts of a view: a setting's
//!   row, which arranges its label and its control by the room it has,
//!   and a section, a heading over a card of rows.
//! - [`dropdown`]: a dropdown whose list is the window's one menu chain.
//! - [`outlined_list`]: rows in a form field with empty content and an error outline.
//! - [`scroll_list`]: a scrollable list of boxes, optionally virtualised,
//!   keeping the reader's place.
//! - [`segmented_control`]: a choice of a few, all shown, as joined parts in one bar.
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

// No panic path in what an app runs: the README's "No panic paths" says the
// rule, and how a module that does not keep it yet says so
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing,
        clippy::string_slice
    )
)]

/// The README, so that its example is compiled with the documentation's.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[macro_use]
mod forward;
mod answering;
pub mod busy;
pub mod button;
mod characters;
#[cfg(feature = "content")]
pub mod content;
pub mod dropdown;
mod focus;
pub mod focus_regions;
pub mod frames;
#[doc(hidden)]
pub mod history;
pub mod hover_card;
mod kept;
mod keyboard_target;
pub mod layout;
mod level;
pub mod list_navigation;
mod list_state;
pub mod look;
mod mark;
mod meaning;
pub mod menu;
pub mod menu_bar;
pub mod menu_parts;
pub mod menu_surface;
pub mod navigation_style;
mod one_stop;
pub mod outlined_list;
pub mod popup;
mod press;
mod pressable;
mod problem;
mod reading;
mod reason;
mod said;
mod scroll;
pub mod scroll_intent;
pub mod scroll_list;
pub mod segmented_control;
pub mod settings;
pub mod short_text_box;
mod slider;
pub mod spacing;
#[cfg(any(test, feature = "spec"))]
pub mod spec;
pub mod split_button;
pub mod surface;
mod switch;
#[cfg_attr(
    not(test),
    expect(
        clippy::indexing_slicing,
        reason = "the tab strip's rebuild as the kit's own"
    )
)]
pub mod tab_strip;
pub mod tabs;

pub mod text_box;
mod text_entry;
pub mod text_menu;
mod text_style;
mod ticked_row;
pub mod toasts;
mod tooltip;
pub mod view;
pub mod window;
mod window_layers;

pub use button::{Button, ButtonLook};
pub use history::{Turn, Undoable};
pub use level::{LEVEL_CAP, Level};
pub use look::Look;
pub use scroll::horizontal_scroll;
pub use short_text_box::{PasswordBox, ShortTextBox};
pub use split_button::SplitButton;
pub use switch::{Toggler, muted_colours, switch, toggler};
pub use text_box::TextBox;
pub use text_menu::{TextMenu, TextMenuHistory, TextMenuWords, text_menu};
pub(crate) use tooltip::native_tooltip;
pub use tooltip::{
    TIP_WIDTH, Tip, link_tooltip, tip_bubble, tip_padding, tooltip_at, tooltip_unless, tooltip_with,
};

#[cfg(test)]
mod button_press_tests;
#[cfg(test)]
mod evidence_tests;
#[cfg(test)]
mod menu_fixture_tests;
#[cfg(test)]
mod menu_parts_tests;
#[cfg(test)]
mod menu_row_press_tests;
#[cfg(test)]
mod short_text_box_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(any(test, feature = "spec"))]
pub(crate) mod test_fonts;
#[cfg(test)]
pub(crate) mod test_renderer;
#[cfg(test)]
mod text_box_tests;

/// The common menu and hover-card surface.
pub mod popup_surface;
