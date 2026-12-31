// SPDX-License-Identifier: GPL-3.0-only

//! A list row's toggle, actions and complete-by-construction menu
//! ([`RowToggle`], [`RowAction`]).
//!
//! Each builds on the kit's existing buttons ([`IconToggle`], [`IconButton`],
//! [`ActionButton::tertiary`]) and converts directly into a [`MenuItem`] so
//! that every toggle and button on a row appears once in the row's menu (M2),
//! after the application's own items, with destructive actions last and set
//! apart (M3).

use super::{ActionButton, IconButton, IconToggle, IntoPart, Menu, MenuItem, Part, Reason};
use cosmic::widget::icon;

/// A toggle at the end of a list row (star, pin, bookmark).
///
/// While it is `on` it shows always; while it is off its room is kept and it
/// appears on row hover or when keyboard focus is anywhere inside the row.
///
/// It takes both its click-action wordings (`[when_off, when_on]`, e.g.
/// `["Add to favourites", "Remove from favourites"]`): the tooltip and the
/// row's menu say what a click will do (M6, H2), while assistive technology is
/// given the state `name` ("Favourite") and whether it is `on`.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::RowToggle;
///
/// #[derive(Clone)]
/// enum Message {
///     Star,
/// }
///
/// let star = RowToggle::new(
///     icon::from_name("starred-symbolic"),
///     "Favourite",
///     false,
///     ["Add to favourites", "Remove from favourites"],
///     Message::Star,
/// );
/// ```
#[derive(Clone, Debug)]
pub struct RowToggle<Message> {
    icon: icon::Handle,
    name: String,
    on: bool,
    when_off: String,
    when_on: String,
    message: Message,
    reason: Reason,
}

impl<Message> RowToggle<Message> {
    /// A toggle showing `icon`, called `name` to assistive technology,
    /// currently `on`, whose tooltip and menu item say `action_words[0]` while
    /// off and `action_words[1]` while on, sending `message` when clicked.
    pub fn new(
        icon: impl Into<icon::Handle>,
        name: impl Into<String>,
        on: bool,
        action_words: [impl Into<String>; 2],
        message: Message,
    ) -> Self {
        let [when_off, when_on] = action_words;
        Self {
            icon: icon.into(),
            name: name.into(),
            on,
            when_off: when_off.into(),
            when_on: when_on.into(),
            message,
            reason: Reason::default(),
        }
    }

    /// It cannot be toggled now, for `reason`, which both the tooltip and the
    /// greyed menu item say.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// Whether the toggle is currently on (always shown on the row).
    #[cfg_attr(not(test), expect(dead_code, reason = "used by ListRow in commit 3"))]
    pub(crate) fn is_on(&self) -> bool {
        self.on
    }

    /// What a click will do right now, for the tooltip and the menu item.
    pub(crate) fn action_word(&self) -> &str {
        if self.on {
            &self.when_on
        } else {
            &self.when_off
        }
    }

    /// The menu item for this toggle: click-action wording, icon, and disabled
    /// reason (M6).
    pub(crate) fn menu_item(&self) -> MenuItem<Message>
    where
        Message: Clone,
    {
        MenuItem::new(self.action_word(), self.message.clone())
            .icon(self.icon.clone())
            .disabled(self.reason.clone())
    }

    /// The toggle as a part of a row, reusing [`IconToggle`] with the
    /// click-action wording as its tooltip.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by ListRow in commit 3"))]
    pub(crate) fn into_part<'a>(self) -> Part<'a, Message>
    where
        Message: Clone + 'a,
    {
        let tip = self.action_word().to_owned();
        let message = self.message;
        IconToggle::new(self.icon, self.name, self.on, move |_| message.clone())
            .disabled(self.reason)
            .tooltip(tip)
    }
}

/// How a [`RowAction`] is drawn on the row.
#[derive(Clone, Debug)]
enum ActionKind {
    Icon {
        icon: icon::Handle,
        destructive: bool,
    },
    Worded,
}

/// A button at the end of a list row, always mirrored into the row's menu (M2).
///
/// Most row actions are icon buttons ([`new`](Self::new),
/// [`destructive`](Self::destructive)); a row may also carry a worded Tertiary
/// action ([`worded`](Self::worded)), such as *Paste* on a password row, which
/// stays in both stages. Call [`or_in_menu`](Self::or_in_menu) on an action
/// that may leave the row in the narrow stage while remaining in the menu.
///
/// ```
/// use cosmic::widget::icon;
/// use household_widgets::view::RowAction;
///
/// #[derive(Clone)]
/// enum Message {
///     Paste,
///     Copy,
///     Remove,
/// }
///
/// let paste = RowAction::worded("Paste", Message::Paste);
/// let copy = RowAction::new(icon::from_name("edit-copy-symbolic"), "Copy", Message::Copy)
///     .or_in_menu();
/// let remove = RowAction::destructive(
///     icon::from_name("edit-delete-symbolic"),
///     "Remove",
///     Message::Remove,
/// );
/// ```
#[derive(Clone, Debug)]
pub struct RowAction<Message> {
    kind: ActionKind,
    label: String,
    message: Message,
    or_in_menu: bool,
    reason: Reason,
}

impl<Message> RowAction<Message> {
    /// An icon button showing `icon`, called `label`, sending `message`.
    pub fn new(icon: impl Into<icon::Handle>, label: impl Into<String>, message: Message) -> Self {
        Self {
            kind: ActionKind::Icon {
                icon: icon.into(),
                destructive: false,
            },
            label: label.into(),
            message,
            or_in_menu: false,
            reason: Reason::default(),
        }
    }

    /// A destructive icon button: placed in the tail group of the row's menu,
    /// set apart by a divider and drawn in the failure tone (M3).
    pub fn destructive(
        icon: impl Into<icon::Handle>,
        label: impl Into<String>,
        message: Message,
    ) -> Self {
        Self {
            kind: ActionKind::Icon {
                icon: icon.into(),
                destructive: true,
            },
            label: label.into(),
            message,
            or_in_menu: false,
            reason: Reason::default(),
        }
    }

    /// A worded button drawn as [`ActionButton::tertiary`]. Stays on the row
    /// in both stages and is added to the menu like every other row action.
    pub fn worded(label: impl Into<String>, message: Message) -> Self {
        Self {
            kind: ActionKind::Worded,
            label: label.into(),
            message,
            or_in_menu: false,
            reason: Reason::default(),
        }
    }

    /// Allows this button to leave the row in the narrow stage; it stays
    /// reachable in the row's menu.
    pub fn or_in_menu(mut self) -> Self {
        self.or_in_menu = true;
        self
    }

    /// It cannot be used now, for `reason`, which both the button's tooltip
    /// and its greyed menu item say.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = reason.into();
        self
    }

    /// Whether this action stays on the row in the narrow stage.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by ListRow in commit 3"))]
    pub(crate) fn stays_when_narrow(&self) -> bool {
        !self.or_in_menu
    }

    /// The menu item for this action (M2, M3).
    pub(crate) fn menu_item(&self) -> MenuItem<Message>
    where
        Message: Clone,
    {
        let item =
            MenuItem::new(self.label.clone(), self.message.clone()).disabled(self.reason.clone());
        match &self.kind {
            ActionKind::Icon { icon, destructive } => {
                let item = item.icon(icon.clone());
                if *destructive {
                    item.destructive()
                } else {
                    item
                }
            }
            ActionKind::Worded => item,
        }
    }

    /// The action as a part of a row, reusing [`IconButton`] or
    /// [`ActionButton::tertiary`].
    #[cfg_attr(not(test), expect(dead_code, reason = "used by ListRow in commit 3"))]
    pub(crate) fn into_part<'a>(self) -> Part<'a, Message>
    where
        Message: Clone + 'a,
    {
        match self.kind {
            ActionKind::Icon { icon, .. } => IconButton::new(icon, self.label, self.message)
                .disabled(self.reason)
                .into(),
            ActionKind::Worded => ActionButton::tertiary(self.label, self.message)
                .disabled(self.reason)
                .into(),
        }
    }
}

/// Builds a row's complete menu from the application's optional `base` menu
/// plus the row's `toggle` and `actions`.
///
/// The toggle and buttons follow the application's own items as a group, each
/// appearing once with its icon and disabled reason (M2). Destructive actions
/// move to the tail group set apart by a divider via `menu::ordered` (M3).
/// Returns an empty [`Menu`] when the row has no menu items at all.
#[cfg_attr(not(test), expect(dead_code, reason = "used by ListRow in commit 3"))]
pub(crate) fn complete_menu<Message: Clone>(
    base: Option<Menu<Message>>,
    toggle: Option<&RowToggle<Message>>,
    actions: &[RowAction<Message>],
) -> Menu<Message> {
    let mut row_items = Menu::new();
    if let Some(toggle) = toggle {
        row_items = row_items.item(toggle.menu_item());
    }
    for action in actions {
        row_items = row_items.item(action.menu_item());
    }
    match base {
        Some(menu) if !menu.is_empty() => menu.append(row_items),
        _ => row_items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Row;
    use crate::test_renderer::renderer;
    use crate::view::{Kind, Part, row, stages};
    use cosmic::iced::Size;

    #[derive(Clone, Debug, PartialEq)]
    enum Msg {
        Edit,
        CopyAddr,
        DeleteApp,
        Star,
        Paste,
        Terminal,
        Remove,
    }

    fn star(on: bool) -> RowToggle<Msg> {
        RowToggle::new(
            icon::from_name("starred-symbolic"),
            "Favourite",
            on,
            ["Add to favourites", "Remove from favourites"],
            Msg::Star,
        )
    }

    // The complete menu holds the application's items, then the row's toggle
    // and non-destructive buttons as a group, then all destructive actions
    // last and set apart (M2, M3), with click-action wording for on and off
    // (M6) and icons carried through.
    #[test]
    fn complete_menu_has_toggle_and_buttons_once_in_m3_order() {
        let base = Menu::new()
            .item(MenuItem::new("Edit", Msg::Edit))
            .item(MenuItem::new("Copy address", Msg::CopyAddr))
            .item(MenuItem::new("Forget host", Msg::DeleteApp).destructive());
        let actions = [
            RowAction::worded("Paste", Msg::Paste),
            RowAction::new(
                icon::from_name("utilities-terminal-symbolic"),
                "Open a terminal",
                Msg::Terminal,
            )
            .or_in_menu(),
            RowAction::destructive(
                icon::from_name("edit-delete-symbolic"),
                "Remove",
                Msg::Remove,
            ),
        ];

        let off_menu = complete_menu(Some(base.clone()), Some(&star(false)), &actions);
        assert_eq!(
            off_menu.outline(),
            vec![
                "Edit",
                "Copy address",
                "—",
                "Add to favourites",
                "Paste",
                "Open a terminal",
                "—",
                "Forget host\tdestructive",
                "Remove\tdestructive",
            ]
        );

        let on_menu = complete_menu(Some(base), Some(&star(true)), &actions);
        assert_eq!(
            on_menu.outline(),
            vec![
                "Edit",
                "Copy address",
                "—",
                "Remove from favourites",
                "Paste",
                "Open a terminal",
                "—",
                "Forget host\tdestructive",
                "Remove\tdestructive",
            ]
        );

        // Icons are carried on icon actions and toggles, none on worded action.
        let icons: Vec<(String, bool)> = on_menu
            .rows()
            .iter()
            .filter_map(|row| match row {
                Row::Item(item) => Some((item.label.clone(), item.icon.is_some())),
                _ => None,
            })
            .collect();
        assert_eq!(
            icons,
            vec![
                ("Edit".into(), false),
                ("Copy address".into(), false),
                ("Forget host".into(), false),
                ("Remove from favourites".into(), true),
                ("Paste".into(), false),
                ("Open a terminal".into(), true),
                ("Remove".into(), true),
            ]
        );
    }

    // A row with no application menu still gets a menu of its toggle and
    // buttons, and disabled reasons carry through to the menu items.
    #[test]
    fn row_without_app_menu_builds_menu_from_controls_and_keeps_reasons() {
        let toggle = star(false).disabled("Read-only list");
        let remove = RowAction::destructive(
            icon::from_name("edit-delete-symbolic"),
            "Remove",
            Msg::Remove,
        )
        .disabled("In use");
        let menu = complete_menu(None, Some(&toggle), &[remove]);
        assert_eq!(
            menu.outline(),
            vec![
                "Add to favourites\tgreyed: Read-only list",
                "—",
                "Remove\tgreyed: In use\tdestructive",
            ]
        );

        // With neither base menu nor controls, the menu is empty.
        let empty: Menu<Msg> = complete_menu(None, None, &[]);
        assert!(empty.is_empty());
    }

    // Toggle and action parts lay out cleanly inside a DenseRow with zero
    // problems, and stays_when_narrow reflects .or_in_menu().
    #[test]
    fn toggle_and_action_parts_lay_out_cleanly() {
        let paste = RowAction::worded("Paste", Msg::Paste);
        let copy = RowAction::new(icon::from_name("edit-copy-symbolic"), "Copy", Msg::Terminal)
            .or_in_menu();
        assert!(paste.stays_when_narrow());
        assert!(!copy.stays_when_narrow());
        assert!(!star(false).is_on());
        assert!(star(true).is_on());

        let bar = row(
            Kind::DenseRow,
            [star(true).into_part(), paste.into_part(), copy.into_part()],
        );
        let view = stages(Vec::<Part<'_, Msg>>::new(), bar);
        assert_eq!(view.problems(&renderer(), Size::new(340.0, 100.0)), []);
    }
}
