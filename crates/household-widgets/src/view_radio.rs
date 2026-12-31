// SPDX-License-Identifier: GPL-3.0-only

//! A radio group: one choice of several, each on its own line, as one Tab stop
//! with arrow navigation in either direction ([`Radio`]).
//!
//! Built on [`ticked_row`](crate::ticked_row) for each option and [`OneStop`]
//! with [`Keys::EitherWay`] for the group's keyboard navigation.

use super::choice::{Offer, Offers};
use super::{
    Beside, Choice, Kind, Leaf, Level, Mistake, Reason, SeenWithin, TipText, Unmeasured, Value,
    Width, measures, unnamed,
};
use crate::hover_card;
use crate::one_stop::{Keys, OneStop};
use crate::pressable::{Said, Standing};
use crate::spacing::SPACE_XXS;
use crate::ticked_row::{self, Mark};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};

/// One choice of several, each option on its own line with an optional
/// description underneath.
///
/// **It does not choose by itself.** A press sends the message for the option's
/// value, the application takes it, and the next view says `chosen` with that
/// value. Moving across options with the arrow keys never chooses one: Space
/// or Enter chooses.
///
/// **One Tab stop.** Tab lands on the chosen option (or the first when none is
/// chosen) and leaves the group on the next Tab. Up, Down, Left, Right, Home
/// and End move between options, including disabled ones so their reasons can
/// be read.
///
/// **Types prevent out-of-range indices**: `chosen` is a value of the
/// application's own type, not an index. A value absent from `choices` shows
/// none chosen.
///
/// ```compile_fail,E0308
/// use household_widgets::view::{Choice, Radio};
///
/// #[derive(Clone, PartialEq)]
/// enum Start { Empty, Last }
///
/// // Passing a number in place of the enum does not compile
/// let _ = Radio::new("Start", [Choice::new(Start::Empty, "Empty")], &0usize, |s| s);
/// ```
///
/// ```
/// use household_widgets::view::{Choice, Part, Radio};
///
/// #[derive(Clone, PartialEq)]
/// enum Start {
///     Empty,
///     Last,
///     Ask,
/// }
///
/// #[derive(Clone)]
/// enum Message {
///     Start(Start),
/// }
///
/// fn start<'a>(chosen: &Start) -> Part<'a, Message> {
///     Radio::new(
///         "When a window opens",
///         [
///             Choice::new(Start::Empty, "Start empty"),
///             Choice::new(Start::Last, "Open what was there last")
///                 .description("Tabs and their folders"),
///             Choice::new(Start::Ask, "Ask each time"),
///         ],
///         chosen,
///         Message::Start,
///     )
///     .into()
/// }
/// ```
#[derive(Clone, Debug, Value)]
pub struct Radio<'a, Message> {
    /// The words and optional description of each choice, which decide size
    faces: Vec<(String, Option<String>)>,
    /// The group's name for assistive technology
    name: Unmeasured<String>,
    /// The choices and which one is chosen (changing which is chosen changes no size)
    offers: Unmeasured<Offers<'a, Message>>,
    /// Why nothing can be chosen now, where nothing can
    reason: Unmeasured<Reason>,
}

impl<'a, Message> Radio<'a, Message> {
    /// A radio group called `name` with `choices`, of which the one matching
    /// `chosen` is selected (or none with `None`, or when no choice matches).
    /// `message` makes the message for the value of the option chosen.
    pub fn new<'c, T: Clone + PartialEq + 'a + 'c>(
        name: impl Into<String>,
        choices: impl IntoIterator<Item = Choice<T>>,
        chosen: impl Into<Option<&'c T>>,
        message: impl Fn(T) -> Message,
    ) -> Self {
        let offers = Offers::new(choices, chosen.into(), message);
        let face = |offer: &Offer<Message>| (offer.words.clone(), offer.description.clone());
        Self {
            faces: offers.all.iter().map(face).collect(),
            name: Unmeasured(name.into()),
            offers: Unmeasured(offers),
            reason: Unmeasured(Reason::default()),
        }
    }

    /// Nothing can be chosen now, for `reason`, which the group's tip says.
    /// An individual option is disabled with [`Choice::disabled`].
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.reason = Unmeasured(reason.into());
        self
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Radio<'a, Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, _: Level, beside: &Beside) -> Element<'a, Message> {
        let group_reason = &self.reason.0;
        let offers = &self.offers.0;
        let group_disabled = group_reason.disables();
        let parts = offers
            .all
            .iter()
            .enumerate()
            .map(|(at, offer)| {
                let is_chosen = offers.chosen == Some(at);
                let enabled = !group_disabled && !offer.reason.disables();
                let own_reason = offer.reason.words().filter(|_| !group_disabled);
                let own_tip = beside.unsaid(own_reason);
                let said_reason = match (offer.description.as_deref(), own_tip.as_deref()) {
                    (Some(desc), Some(tip)) => Some(format!("{desc}\n{tip}")),
                    (Some(desc), None) => Some(desc.to_owned()),
                    (None, Some(tip)) => Some(tip.to_owned()),
                    (None, None) => None,
                };
                let option = ticked_row::row(
                    offer.words.clone(),
                    offer.description.clone(),
                    Mark::Circle(is_chosen),
                    enabled,
                    enabled.then(|| offer.message.clone()),
                    Said {
                        name: Some(offer.words.clone()),
                        standing: Standing::OneOf(is_chosen),
                        reason: said_reason,
                        ..Said::default()
                    },
                )
                .always_a_stop();
                hover_card::tip(option.into(), own_tip.as_deref())
            })
            .collect();
        Element::new(RadioGroup {
            id: Id::unique(),
            name: self.name.0.clone(),
            reason: beside.description(group_reason.words()),
            parts,
            chosen: offers.chosen,
            gap: Kind::RowList.gap(),
        })
    }

    fn seen_within(&self, _: Level) -> SeenWithin {
        SeenWithin::sides(SPACE_XXS, SPACE_XXS)
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        let said = said.as_ref().and_then(TipText::words);
        Some(TipText::lines([said, self.reason.0.words()]))
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(Some(&self.name.0));
        mistakes.extend(self.reason.0.mistake());
        mistakes.extend(self.offers.0.wrong.mistakes());
        mistakes
    }

    fn width(&self) -> Width {
        Width::shrinks_to(measures::LABEL)
    }
}

/// The column of radio options, acting as one Tab stop via [`OneStop`]
struct RadioGroup<'a, Message> {
    id: Id,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    name: String,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    reason: Option<String>,
    parts: Vec<Element<'a, Message>>,
    chosen: Option<usize>,
    gap: f32,
}

impl<Message> RadioGroup<'_, Message> {
    fn one_stop(&self) -> OneStop {
        OneStop {
            keys: Keys::EitherWay,
            chosen: self.chosen,
        }
    }
}

impl<Message: Clone + 'static> Widget<Message, Theme, Renderer> for RadioGroup<'_, Message> {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        OneStop::diff(tree, &mut self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if self.parts.is_empty() {
            return layout::Node::new(Size::ZERO);
        }
        let child_limits = limits.loose();
        let mut nodes = Vec::with_capacity(self.parts.len());
        let mut width: f32 = 0.0;
        let mut y: f32 = 0.0;
        for (at, (part, state)) in self.parts.iter_mut().zip(&mut tree.children).enumerate() {
            if at > 0 {
                y += self.gap;
            }
            let node = part.as_widget_mut().layout(state, renderer, &child_limits);
            let size = node.size();
            width = width.max(size.width);
            nodes.push(node.move_to(Point::new(0.0, y)));
            y += size.height;
        }
        let size = limits.resolve(Length::Shrink, Length::Shrink, Size::new(width, y));
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.one_stop().operate_children(
            &mut self.parts,
            &mut tree.children,
            layout,
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.one_stop().update_children(
            &mut self.parts,
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        OneStop::mouse_interaction_children(
            &self.parts,
            &tree.children,
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let parts = self.parts.iter().zip(&tree.children);
        for ((part, state), place) in parts.zip(layout.children()) {
            part.as_widget()
                .draw(state, renderer, theme, style, place, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.parts,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        OneStop::radio_group_a11y(
            &self.id,
            Some(&self.name),
            self.reason.as_deref(),
            &self.parts,
            &tree.children,
            layout,
            cursor,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::{boxes_in, named};
    use super::super::{ActionButton, IntoPart, Part, check, column, stages};
    use super::*;
    use crate::spacing::toggle_height;
    use crate::test_renderer::renderer;
    use crate::window::fixture::{Mounted, key_down};
    use cosmic::iced::keyboard::{self, Key, key::Named};
    use std::cell::Cell;
    use std::time::Instant;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Start {
        Empty,
        Last,
        Ask,
        Removed,
    }

    fn start_radio(chosen: &Start) -> Radio<'static, Start> {
        Radio::new(
            "When a window opens",
            [
                Choice::new(Start::Empty, "Start empty"),
                Choice::new(Start::Last, "Open what was there last")
                    .description("Tabs and their folders"),
                Choice::new(Start::Ask, "Ask each time"),
            ],
            chosen,
            |value| value,
        )
    }

    #[test]
    fn the_radio_group_may_be_kept_by_value() {
        let renderer = renderer();
        for chosen in [Start::Empty, Start::Last, Start::Ask, Start::Removed] {
            let radio = start_radio(&chosen);
            assert_eq!(check::<Start, _>(&radio, &renderer), [], "{chosen:?}");
        }
        let disabled = start_radio(&Start::Empty).disabled("Managed by profile");
        assert_eq!(check::<Start, _>(&disabled, &renderer), []);
    }

    // Mounted: Radio is one Tab stop; Up/Down, Left/Right, Home/End pass over
    // options without choosing; Space or Enter chooses; disabled options can be
    // reached and do not choose.
    #[test]
    fn radio_passes_over_options_without_choosing_and_enters_chooses() {
        #[derive(Clone, Debug, PartialEq)]
        enum Msg {
            Before,
            Pick(Start),
            After,
        }
        let view = || -> Element<'static, Msg> {
            let group = Radio::new(
                "When a window opens",
                [
                    Choice::new(Start::Empty, "Start empty"),
                    Choice::new(Start::Last, "Open what was there last")
                        .disabled("No previous session"),
                    Choice::new(Start::Ask, "Ask each time"),
                ],
                &Start::Empty,
                Msg::Pick,
            );
            let page = column(
                Kind::GroupRelated,
                [
                    ActionButton::secondary("Before", Msg::Before).into(),
                    group.into(),
                    ActionButton::secondary("After", Msg::After).into(),
                ],
            );
            stages(Vec::<Part<'static, Msg>>::new(), page).into()
        };

        let mut window = Mounted::new(Size::new(400.0, 300.0));
        window.frame(&view, Instant::now());

        // Tab lands on Before, then the chosen radio option, then After (one stop)
        window.tab(&view, false);
        assert_eq!(window.key(&view, Named::Enter), [Msg::Before]);
        window.tab(&view, false);
        assert_eq!(window.key(&view, Named::Enter), [Msg::Pick(Start::Empty)]);
        window.tab(&view, false);
        assert_eq!(window.key(&view, Named::Enter), [Msg::After]);

        // Shift+Tab back into the group: arrow keys move without sending any message
        window.tab(&view, true);
        // Down -> disabled second option (reached, Enter sends nothing)
        assert_eq!(window.key(&view, Named::ArrowDown), []);
        assert_eq!(window.key(&view, Named::Enter), []);
        // Right (either way!) -> third option, still no message until Space/Enter
        assert_eq!(window.key(&view, Named::ArrowRight), []);
        let space = Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(" ".into()),
            modified_key: Key::Character(" ".into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: Some(" ".into()),
            repeat: false,
        });
        assert_eq!(window.send(&view, &[space]), [Msg::Pick(Start::Ask)]);
        // Left -> back to second, Up -> back to first
        assert_eq!(window.key(&view, Named::ArrowLeft), []);
        assert_eq!(window.key(&view, Named::ArrowUp), []);
        assert_eq!(window.key(&view, Named::Enter), [Msg::Pick(Start::Empty)]);
        // End -> last, Home -> first
        assert_eq!(window.key(&view, Named::End), []);
        assert_eq!(window.key(&view, Named::Enter), [Msg::Pick(Start::Ask)]);
        assert_eq!(window.key(&view, Named::Home), []);
        assert_eq!(window.key(&view, Named::Enter), [Msg::Pick(Start::Empty)]);
    }

    // When the option holding keyboard focus is removed, focus moves to the
    // option now at its place (or the last when the tail went).
    #[test]
    fn focus_moves_to_neighbour_when_focused_option_goes() {
        for (move_key, left, expected) in [
            (
                Named::ArrowDown,
                &[Start::Empty, Start::Ask][..],
                Start::Ask,
            ),
            (Named::End, &[Start::Empty, Start::Last][..], Start::Last),
        ] {
            let removed = Cell::new(false);
            let view = || -> Element<'static, Start> {
                let choices: Vec<_> = if removed.get() {
                    left.iter()
                        .map(|&s| Choice::new(s, format!("{s:?}")))
                        .collect()
                } else {
                    [Start::Empty, Start::Last, Start::Ask]
                        .into_iter()
                        .map(|s| Choice::new(s, format!("{s:?}")))
                        .collect()
                };
                let group = Radio::new("Startup", choices, &Start::Empty, |v| v);
                stages(Vec::<Part<'static, Start>>::new(), group.into_part()).into()
            };
            let mut window = Mounted::new(Size::new(400.0, 200.0));
            window.frame(&view, Instant::now());
            window.tab(&view, false);
            assert_eq!(window.key(&view, move_key), []);
            removed.set(true);
            window.frame(&view, Instant::now());
            assert_eq!(window.key(&view, Named::Enter), [expected], "{move_key:?}");
        }
    }

    // A wholly disabled radio group accepts neither pointer presses nor
    // Space/Enter on any option, while keeping arrow traversal to read reasons.
    #[test]
    fn wholly_disabled_group_sends_nothing_on_pointer_or_keys() {
        let view = || -> Element<'static, Start> {
            let group = start_radio(&Start::Last).disabled("Managed by profile");
            stages(Vec::<Part<'static, Start>>::new(), group.into_part()).into()
        };
        let mut window = Mounted::new(Size::new(400.0, 200.0));
        window.frame(&view, Instant::now());
        assert_eq!(
            window.press(&view, Point::new(40.0, 14.0), mouse::Button::Left),
            []
        );
        window.tab(&view, false);
        assert_eq!(window.key(&view, Named::Enter), []);
        assert_eq!(window.key(&view, Named::ArrowDown), []);
        assert_eq!(window.key(&view, Named::Enter), []);
    }

    // Long option words wrap in narrow room.
    #[test]
    fn long_words_wrap_in_narrow_room() {
        let radio = Radio::new(
            "Startup",
            [
                Choice::new(
                    Start::Last,
                    "Open every window and folder that was open last time",
                )
                .description("Keeps tabs, panes and working folders"),
                Choice::new(Start::Empty, "Empty"),
            ],
            &Start::Empty,
            |v| v,
        )
        .named("radio");
        let wide = named(&boxes_in(&radio, 500.0, 200.0), "radio");
        let narrow = named(&boxes_in(&radio, 180.0, 300.0), "radio");
        assert!(narrow.height > wide.height, "{wide:?} vs {narrow:?}");
        assert!(wide.height >= 2.0 * toggle_height());
    }

    // Keys::EitherWay accepts both vertical and horizontal arrows, Home and End.
    #[test]
    fn keys_either_way_handles_all_four_arrows() {
        use crate::list_navigation::Direction;
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::ArrowUp)),
            Some(Direction::Previous)
        );
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::ArrowLeft)),
            Some(Direction::Previous)
        );
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::ArrowDown)),
            Some(Direction::Next)
        );
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::ArrowRight)),
            Some(Direction::Next)
        );
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::Home)),
            Some(Direction::First)
        );
        assert_eq!(
            Keys::EitherWay.direction(&key_down(Named::End)),
            Some(Direction::Last)
        );
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_hears_group_name_places_and_chosen() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::{Role, Toggled};

        let mut element: Element<'_, Start> = stages(
            Vec::<Part<'_, Start>>::new(),
            start_radio(&Start::Last).into_part(),
        )
        .into();
        let mut tree = Tree::new(&element);
        tree.diff(&mut element);
        let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 200.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer(), &limits);
        let told =
            element
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        let group = told.root()[0].node();
        assert_eq!(group.role(), Role::RadioGroup);
        assert_eq!(group.label(), Some("When a window opens"));
        assert_eq!(group.size_of_set(), Some(3));

        let radios: Vec<_> = told
            .children()
            .iter()
            .map(|n| n.node())
            .filter(|n| n.role() == Role::RadioButton)
            .collect();
        assert_eq!(radios.len(), 3);
        assert_eq!(
            radios
                .iter()
                .map(|n| (n.label(), n.position_in_set(), n.size_of_set(), n.toggled()))
                .collect::<Vec<_>>(),
            vec![
                (Some("Start empty"), Some(0), None, Some(Toggled::False)),
                (
                    Some("Open what was there last"),
                    Some(1),
                    None,
                    Some(Toggled::True),
                ),
                (Some("Ask each time"), Some(2), None, Some(Toggled::False)),
            ]
        );
        assert_eq!(radios[1].description(), Some("Tabs and their folders"));

        // A wholly disabled group tells assistive technology the group's
        // reason and marks every option disabled.
        let mut disabled: Element<'_, Start> = stages(
            Vec::<Part<'_, Start>>::new(),
            start_radio(&Start::Last)
                .disabled("Managed by profile")
                .into_part(),
        )
        .into();
        let mut tree = Tree::new(&disabled);
        tree.diff(&mut disabled);
        let node = disabled
            .as_widget_mut()
            .layout(&mut tree, &renderer(), &limits);
        let told =
            disabled
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        assert_eq!(
            told.root()[0].node().description(),
            Some("Managed by profile")
        );
        assert!(
            told.children()
                .iter()
                .map(|n| n.node())
                .filter(|n| n.role() == Role::RadioButton)
                .all(|n| n.is_disabled())
        );

        // An unknown value shows none chosen
        let mut unknown: Element<'_, Start> = stages(
            Vec::<Part<'_, Start>>::new(),
            start_radio(&Start::Removed).into_part(),
        )
        .into();
        let mut tree = Tree::new(&unknown);
        tree.diff(&mut unknown);
        let node = unknown
            .as_widget_mut()
            .layout(&mut tree, &renderer(), &limits);
        let told =
            unknown
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable);
        assert!(
            told.children()
                .iter()
                .map(|n| n.node())
                .filter(|n| n.role() == Role::RadioButton)
                .all(|n| n.toggled() == Some(Toggled::False))
        );
    }
}
