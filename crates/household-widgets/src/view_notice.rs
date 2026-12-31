// SPDX-License-Identifier: GPL-3.0-only

//! A status notice: a sentence with an icon about success, a warning or a
//! failure ([`Notice`]).
//!
//! Meaning is never told by colour alone: every notice has the theme's icon
//! for its meaning, words of its own, and the meaning named first for
//! assistive technology. It is subtle inline by default, or
//! [`emphasised`](Notice::emphasised) as a tinted banner with a contour where
//! it is the main thing to know. It takes at most one action, which moves
//! under the words when width is tight, aligned with the notice's words.
//!
//! Its tones are chosen on the window's ground (`theme.current_container().base`).

use super::part::{announced, decorated};
use super::{
    ActionButton, Icon, IntoPart, Kind, Leaf, Level, Meaning, Mistake, Part, TextStyle, Value,
    Width, column, frame, leaf, own_root, row,
};
use crate::forward::{InChild, untold};
use crate::meaning;
use crate::spacing::SPACE_XXS;
use crate::surface;
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Alignment, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::borrow::Cow;

/// A status notice: a [`Meaning`] and its words, subtle or
/// [`emphasised`](Self::emphasised), with at most one [`action`](Self::action).
///
/// Its tones are chosen on the window's ground (`theme.current_container().base`).
///
/// It cannot be made without a meaning and words:
///
/// ```compile_fail,E0061
/// use household_widgets::view::{Meaning, Notice};
///
/// let notice: Notice<'_, ()> = Notice::new(Meaning::Warning);
/// ```
///
/// ```compile_fail,E0061
/// use household_widgets::view::Notice;
///
/// let notice: Notice<'_, ()> = Notice::new("The sign-in has expired");
/// ```
///
/// ```
/// use household_widgets::view::{Meaning, Notice, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Edit(u32),
/// }
///
/// fn warning<'a>(id: u32) -> Part<'a, Message> {
///     Notice::new(Meaning::Warning, "This scheme is missing two colours")
///         .action("Edit the scheme", Message::Edit(id))
///         .into()
/// }
///
/// fn expired<'a>() -> Part<'a, Message> {
///     Notice::new(Meaning::Failure, "The sign-in has expired")
///         .emphasised()
///         .into()
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Notice<'a, Message> {
    meaning: Meaning,
    words: Cow<'a, str>,
    emphasised: bool,
    action: Option<(String, Message)>,
}

impl<'a, Message> Notice<'a, Message> {
    /// A subtle notice with `meaning` and `words`.
    ///
    /// Words with nothing in them are reported by
    /// [`View::problems`](super::View::problems) as
    /// [`Mistake::StatusWithNoWords`].
    pub fn new(meaning: Meaning, words: impl Into<Cow<'a, str>>) -> Self {
        Self {
            meaning,
            words: words.into(),
            emphasised: false,
            action: None,
        }
    }

    /// Drawn as a tinted banner with a contour, where the notice is the main
    /// thing to know or blocks the work.
    pub fn emphasised(mut self) -> Self {
        self.emphasised = true;
        self
    }

    /// With one action beside the words, or under them in less room. Calling
    /// this again replaces the earlier action, so a notice has one at most.
    pub fn action(mut self, label: impl Into<String>, message: Message) -> Self {
        self.action = Some((label.into(), message));
        self
    }
}

impl<'a, Message: Clone + 'a> IntoPart<'a, Message> for Notice<'a, Message> {
    fn into_part(self) -> Part<'a, Message> {
        let Self {
            meaning,
            words,
            emphasised,
            action,
        } = self;
        let mistake = words
            .trim()
            .is_empty()
            .then_some(Mistake::StatusWithNoWords);
        let said = format!("{}: {words}", meaning::name(meaning));
        let body: Part<'a, Message> = leaf(Body {
            meaning,
            words,
            emphasised,
        });
        let inner = match action {
            None => body,
            Some((label, message)) => {
                let button: Part<'a, Message> = ActionButton::tertiary(label, message).into();
                // Both arrangements wrap the action in a frame so the toolkit
                // matches the button in place and keeps its keyboard focus
                // when width crosses between the wide row and narrow column.
                // Under the words, Kind::Indented aligns the action's word
                // with the notice's words (16 px icon + 8 px gap = SPACE_M).
                own_root(
                    [row(
                        Kind::GroupRelated,
                        [body.clone(), frame(Kind::RowList, button.clone())],
                    )],
                    column(Kind::RowList, [body, frame(Kind::Indented, button)]),
                )
            }
        };
        let wrap = move |content| {
            Element::new(Banner {
                id: Id::unique(),
                content,
                meaning,
                emphasised,
                said: said.clone(),
            })
        };
        let part = match emphasised {
            true => decorated(Kind::Notice, inner, wrap),
            false => announced(inner, wrap),
        };
        part.mistaken(mistake)
    }
}

impl<'a, Message: Clone + 'a> From<Notice<'a, Message>> for Part<'a, Message> {
    fn from(notice: Notice<'a, Message>) -> Self {
        notice.into_part()
    }
}

/// The meaning's icon beside its wrapping words. In an emphasised notice the
/// banner's surface hands down the meaning's text and icon colours; in a subtle
/// notice [`meaning::tinted`] derives them on the window's ground.
#[derive(Clone, Debug, Value)]
struct Body<'a> {
    meaning: Meaning,
    words: Cow<'a, str>,
    emphasised: bool,
}

impl<'a, Message: 'a> Leaf<'a, Message> for Body<'a> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        let style = match self.emphasised {
            true => TextStyle::InterfaceEmphasised,
            false => TextStyle::Interface,
        };
        let sign = Icon::meaning(self.meaning, meaning::name(self.meaning));
        let icon = widget::container(sign.draw(style.letter_sized(), form))
            .height(Length::Fixed(style.line()))
            .align_y(Alignment::Center);
        let content: Element<'a, Message> = widget::row::with_capacity(2)
            .push(icon)
            .push(untold(style.text(self.words.clone())))
            .spacing(SPACE_XXS)
            .into();
        match self.emphasised {
            true => content,
            false => meaning::tinted(self.meaning, meaning::window_ground, content),
        }
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// The notice's outer wrapper: paints the meaning's surface
/// ([`surface::of_meaning`]) when emphasised, and gives assistive technology a
/// status or alert node naming the meaning first, silencing inner nodes with
/// `Live::Off`.
struct Banner<'a, Message> {
    id: Id,
    content: Element<'a, Message>,
    meaning: Meaning,
    emphasised: bool,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    said: String,
}

impl<Message> Widget<Message, Theme, Renderer> for Banner<'_, Message> {
    forward_widget!(
        Message,
        Theme,
        Renderer;
        children,
        diff,
        size,
        layout,
        operate,
        update,
        mouse_interaction,
        overlay,
        drag_destinations
    );

    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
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
        let handed;
        let inner_style = if self.emphasised {
            let paint = surface::of_meaning(self.meaning, meaning::window_ground(theme), theme);
            surface::draw(renderer, &paint, layout.bounds(), None, &[]);
            handed = paint.handed_on(style);
            &handed
        } else {
            style
        };
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            inner_style,
            layout,
            cursor,
            viewport,
        );
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Live, Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let is_alert = self.emphasised && self.meaning == Meaning::Failure;
        let mut node = Node::new(match is_alert {
            true => Role::Alert,
            false => Role::Status,
        });
        let bounds = layout.bounds();
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_live(match is_alert {
            true => Live::Assertive,
            false => Live::Polite,
        });
        node.set_label(self.said.clone());
        let mut told = self
            .content
            .as_widget()
            .a11y_nodes_in(layout, &tree.children, cursor);
        crate::forward::quiet_inside(&mut told);
        A11yTree::node_with_child_tree(A11yNode::new(node, self.id.clone()), told)
    }
}

#[cfg(test)]
mod tests {
    use super::super::part_tests::{boxes_in, named};
    use super::super::{check, stages};
    use super::*;
    use crate::spacing::SPACE_S;
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use cosmic::iced::Point;
    use cosmic::iced::keyboard::key::Named;
    use std::time::Instant;

    #[test]
    fn the_notice_body_may_be_kept_by_value() {
        let renderer = renderer();
        for meaning in Meaning::ALL {
            for emphasised in [false, true] {
                let body = Body {
                    meaning,
                    words: Cow::Borrowed("This scheme is missing two colours"),
                    emphasised,
                };
                assert_eq!(
                    check::<(), _>(&body, &renderer),
                    [],
                    "{meaning:?} {emphasised}"
                );
            }
        }
    }

    // Words wrap in narrow room and the action moves under them, its word
    // aligned with the notice's words. Pressing the action sends its message.
    #[test]
    fn words_wrap_and_action_moves_under_in_narrow_room() {
        for emphasised in [false, true] {
            let notice = || {
                let mut notice = Notice::new(
                    Meaning::Warning,
                    "This scheme is missing two colours for its cards",
                )
                .action("Edit the scheme", 4_u8);
                if emphasised {
                    notice = notice.emphasised();
                }
                notice.named("notice")
            };
            let wide_view = stages(Vec::<Part<'_, u8>>::new(), notice());
            assert_eq!(
                wide_view.problems(&renderer(), Size::new(560.0, 200.0)),
                [],
                "{emphasised}"
            );
            let wide_boxes = boxes_in(&notice(), 560.0, 200.0);
            let narrow_boxes = boxes_in(&notice(), 220.0, 200.0);
            let wide = named(&wide_boxes, "notice");
            let narrow = named(&narrow_boxes, "notice");
            assert!(
                narrow.height > wide.height,
                "narrow should wrap and stack action: wide={wide:?} narrow={narrow:?}"
            );
            // In narrow room, the action's visible word (box.x + SPACE_S) lines
            // up with the notice's words (content left + icon + SPACE_XXS).
            let mut narrow_window = Mounted::new(Size::new(220.0, 200.0));
            let narrow_view = || -> Element<'static, u8> {
                stages(Vec::<Part<'static, u8>>::new(), notice()).into()
            };
            narrow_window.frame(&narrow_view, Instant::now());
            narrow_window.tab(&narrow_view, false);
            let mut probe = crate::focus::FocusProbe::default();
            narrow_window.operate(&narrow_view, &mut probe);
            let action = probe.focused_bounds().expect("action button");
            let content_x = narrow.x
                + if emphasised {
                    Kind::Notice.inset().left
                } else {
                    0.0
                };
            let words_x = content_x + f32::from(TextStyle::Interface.letter_sized()) + SPACE_XXS;
            assert_eq!(
                action.x + SPACE_S,
                words_x,
                "action word must align with notice words (emphasised={emphasised})"
            );
            assert!(
                action.x >= narrow.x,
                "action box stays within the notice: {action:?} in {narrow:?}"
            );
        }

        // Two unnamed notices with actions in one column do not collide on names
        let pair = column(
            Kind::GroupRelated,
            [
                Notice::new(Meaning::Warning, "Missing colours")
                    .action("Edit", 1_u8)
                    .into(),
                Notice::new(Meaning::Warning, "Missing colours")
                    .action("Edit", 2_u8)
                    .emphasised()
                    .into(),
            ],
        );
        let pair_view = stages(Vec::<Part<'_, u8>>::new(), pair);
        assert_eq!(pair_view.problems(&renderer(), Size::new(500.0, 200.0)), []);

        // Pressing the action sends its message
        let view = || {
            let notice = Notice::new(Meaning::Warning, "Missing colours")
                .action("Edit the scheme", 9_u8)
                .into_part();
            stages(Vec::<Part<'static, u8>>::new(), notice).into()
        };
        let mut window = Mounted::new(Size::new(400.0, 100.0));
        window.frame(&view, Instant::now());
        // Action stands at the right end of the wide row
        let sent = window.press(&view, Point::new(340.0, 16.0), mouse::Button::Left);
        assert_eq!(sent, [9]);
    }

    // Tab to the action in wide room, narrow the window so the arrangement
    // switches to the narrow column, and press Enter: focus stays on the
    // action and sends its message.
    #[test]
    fn action_keeps_focus_when_arrangement_changes() {
        for emphasised in [false, true] {
            let view = move || -> Element<'static, u8> {
                let mut notice = Notice::new(
                    Meaning::Warning,
                    "This scheme is missing two colours for its cards",
                )
                .action("Edit the scheme", 5);
                if emphasised {
                    notice = notice.emphasised();
                }
                stages(Vec::<Part<'static, u8>>::new(), notice.into_part()).into()
            };
            let mut window = Mounted::new(Size::new(560.0, 200.0));
            window.frame(&view, Instant::now());
            assert!(window.tab(&view, false).is_some(), "{emphasised}");
            window.resize(Size::new(220.0, 200.0));
            window.frame(&view, Instant::now());
            assert_eq!(
                window.key(&view, Named::Enter),
                [5],
                "action must keep focus across resize (emphasised={emphasised})"
            );
        }
    }

    // A subtle notice has no box and therefore no frame round it.
    #[test]
    fn a_subtle_notice_has_no_frame() {
        let subtle: crate::layout::Child<'static, ()> =
            Notice::new(Meaning::Warning, "Missing colours")
                .into_part()
                .into();
        assert_eq!(subtle.frames(Level::Preferred), [0, 0]);
    }

    // Subtle and emphasised notices inside a card start at its inset, one under
    // the other.
    #[test]
    fn notices_on_a_card_stand_at_its_inset_with_no_problem() {
        let card = || {
            frame(
                Kind::Card,
                column(
                    Kind::GroupRelated,
                    [
                        Notice::new(Meaning::Success, "Saved 3 files").named("subtle"),
                        Notice::new(Meaning::Warning, "Missing two colours")
                            .action("Edit", 1_u8)
                            .emphasised()
                            .named("banner"),
                    ],
                ),
            )
            .named("card")
        };
        let view = stages(Vec::<Part<'_, u8>>::new(), card());
        assert_eq!(view.problems(&renderer(), Size::new(420.0, 200.0)), []);
        let boxes = view.shown(&renderer(), Size::new(420.0, 200.0)).boxes();
        let card_box = named(&boxes, "card");
        let subtle_box = named(&boxes, "card/subtle");
        let banner_box = named(&boxes, "card/banner");
        assert_eq!(subtle_box.x, card_box.x + Kind::Card.inset().left);
        assert_eq!(banner_box.x, card_box.x + Kind::Card.inset().left);
        assert!(banner_box.y > subtle_box.y + subtle_box.height);
    }

    // Blank words are reported as StatusWithNoWords.
    #[test]
    fn blank_words_are_a_mistake() {
        let view = stages(
            Vec::<Part<'_, ()>>::new(),
            Notice::new(Meaning::Failure, "  ").named("notice"),
        );
        let mistakes: Vec<_> = view
            .problems(&renderer(), Size::new(400.0, 100.0))
            .into_iter()
            .map(|problem| problem.mistake)
            .collect();
        assert_eq!(mistakes, [Mistake::StatusWithNoWords]);
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_hears_status_or_alert_with_meaning_first() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::{Live, Role};

        let inspect = |notice: Notice<'static, u8>| {
            let mut element: Element<'_, u8> =
                stages(Vec::<Part<'_, u8>>::new(), notice.into_part()).into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 100.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            let told = element.as_widget().a11y_nodes(
                Layout::new(&node),
                &tree,
                mouse::Cursor::Unavailable,
            );
            told.root()
                .iter()
                .chain(told.children())
                .map(|node| node.node().clone())
                .collect::<Vec<_>>()
        };

        let subtle_warn = inspect(
            Notice::new(Meaning::Warning, "This scheme is missing two colours").action("Edit", 1),
        );
        assert_eq!(subtle_warn[0].role(), Role::Status);
        assert_eq!(subtle_warn[0].live(), Some(Live::Polite));
        assert_eq!(
            subtle_warn[0].label(),
            Some("Warning: This scheme is missing two colours")
        );
        let button = subtle_warn
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some("Edit"))
            .expect("action button");
        assert_eq!(
            button.live(),
            Some(Live::Off),
            "controls inside a live notice must not inherit its live setting"
        );

        let subtle_fail = inspect(Notice::new(Meaning::Failure, "The sign-in has expired"));
        assert_eq!(subtle_fail[0].role(), Role::Status);
        assert_eq!(subtle_fail[0].live(), Some(Live::Polite));
        assert_eq!(
            subtle_fail[0].label(),
            Some("Failed: The sign-in has expired")
        );

        let emph_fail =
            inspect(Notice::new(Meaning::Failure, "The sign-in has expired").emphasised());
        assert_eq!(emph_fail[0].role(), Role::Alert);
        assert_eq!(emph_fail[0].live(), Some(Live::Assertive));
        assert_eq!(
            emph_fail[0].label(),
            Some("Failed: The sign-in has expired")
        );

        let emph_ok = inspect(Notice::new(Meaning::Success, "Saved 3 files").emphasised());
        assert_eq!(emph_ok[0].role(), Role::Status);
        assert_eq!(emph_ok[0].live(), Some(Live::Polite));
        assert_eq!(emph_ok[0].label(), Some("Done: Saved 3 files"));
    }
}
