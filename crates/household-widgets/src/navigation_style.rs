// SPDX-License-Identifier: GPL-3.0-only

//! Presentation for navigation between fixed sections. Content tabs and action
//! buttons have different selection and typography rules.
//!
//! [`NavigationButton`] is one entry: a [`Pressable`] with the content the
//! application gives it, drawn by [`paint`]. What pressing is, and the
//! keyboard's outline inside the entry's own edge, are every button's
//! (`pressable.rs`).

use crate::button::{Ink, Paint, State};
use crate::pressable::{Pressable, Said, Standing};
use crate::surface::Corners;
use cosmic::iced::{Alignment, Color, Length, Padding};
use cosmic::{Element, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prominence {
    Prominent,
    NonProminent,
}

/// The paint of an entry in `state`: `current` where it is the place being
/// read. An entry's words are in the `InterfaceEmphasised` style
/// (`text_style`), current or not, so that being current moves nothing.
pub fn paint(prominence: Prominence, current: bool, state: State, theme: &Theme) -> Paint {
    let c = theme.cosmic();
    let hovered = matches!(state, State::Hovered | State::Pressed);
    let mut wash: Color = c.palette.neutral_5.into();
    wash.a = if hovered { 0.30 } else { 0.20 };
    let (mut fill, on) = crate::muted_colours(theme);
    let prominent = prominence == Prominence::Prominent && current;
    let mut ink: Color = if prominent {
        on
    } else if current {
        c.accent_text_color().into()
    } else {
        c.on_bg_color().into()
    };
    if state == State::Disabled {
        fill.a *= 0.5;
        wash.a *= 0.5;
        ink.a *= 0.5;
    }
    Paint {
        background: if prominent {
            Some(fill)
        } else {
            (current || hovered).then_some(wash)
        },
        overlay: (prominent && hovered).then_some(wash),
        text: Ink::Colour(ink),
        icon: Ink::Colour(ink),
        border: None,
        corners: CORNERS.radius(theme),
    }
}

/// The corners of an entry
pub(crate) const CORNERS: Corners = Corners::Small;

/// The space round the content of an entry that is told no padding
const PADDING: f32 = 5.0;

/// A button that goes to a fixed section
pub struct NavigationButton<'a, M> {
    content: Element<'a, M>,
    prominence: Prominence,
    current: bool,
    id: Option<cosmic::widget::Id>,
    padding: Padding,
    width: Length,
    height: Length,
    on_press: Option<M>,
    on_press_down: Option<M>,
    name: Option<String>,
    reason: Option<String>,
}

impl<'a, M: Clone + 'a> NavigationButton<'a, M> {
    pub fn new(content: impl Into<Element<'a, M>>, prominence: Prominence, current: bool) -> Self {
        Self {
            content: content.into(),
            prominence,
            current,
            id: None,
            padding: Padding::new(PADDING),
            width: Length::Shrink,
            height: Length::Shrink,
            on_press: None,
            on_press_down: None,
            name: None,
            reason: None,
        }
    }
    pub fn id(mut self, id: cosmic::widget::Id) -> Self {
        self.id = Some(id);
        self
    }
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }
    /// What a press does: by a pointer when it comes up, by a key, and
    /// through assistive technology. An entry with neither this nor
    /// [`on_press_down`](Self::on_press_down) is disabled
    pub fn on_press(self, message: M) -> Self {
        self.on_press_maybe(Some(message))
    }
    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }
    /// What the pointer's going down does: an entry that can be taken hold
    /// of and dragged is gone to then. A key does not send it. An entry with
    /// this alone takes the pointer's release too, and leaves Space and Enter
    /// to the application
    pub fn on_press_down(mut self, message: M) -> Self {
        self.on_press_down = Some(message);
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    /// A height of its own, with the content in the middle of it, in place
    /// of the content's and its padding's.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
    /// Its name to assistive technology. Without one the words in its
    /// content name it; an entry that is an icon alone has none and is to be
    /// told.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    /// Why it is disabled, said to assistive technology while it is. A
    /// person who sees it is told by its tip, which is the caller's.
    pub fn reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }
}

impl<'a, M: Clone + 'a> From<NavigationButton<'a, M>> for Element<'a, M> {
    fn from(entry: NavigationButton<'a, M>) -> Self {
        let (prominence, current) = (entry.prominence, entry.current);
        let mut button = Pressable::new(entry.content, move |state, theme| {
            paint(prominence, current, state, theme)
        })
        .padding(entry.padding)
        .width(entry.width)
        .height(entry.height)
        .align_x(Alignment::Start)
        .on_press_maybe(entry.on_press)
        .on_press_down_maybe(entry.on_press_down)
        .said(Said {
            name: entry.name,
            standing: Standing::Current(current),
            reason: entry.reason,
            ..Said::default()
        });
        if let Some(id) = entry.id {
            button = button.id(id);
        }
        button.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_renderer::renderer;
    use cosmic::iced::advanced::widget::{Operation, Tree, operation};
    use cosmic::iced::advanced::{Layout, layout, mouse, renderer};
    use cosmic::iced::{Rectangle, Size};

    #[test]
    fn native_hover_replaces_the_current_wash_and_keeps_prominent_fill() {
        for theme in [Theme::light(), Theme::dark()] {
            let mut current: Color = theme.cosmic().palette.neutral_5.into();
            current.a = 0.20;
            let mut hover = current;
            hover.a = 0.30;
            let ordinary = |state| paint(Prominence::NonProminent, false, state, &theme);
            assert_eq!(ordinary(State::Rest).background, None);
            assert_eq!(ordinary(State::Hovered).background, Some(hover));
            let selected = |state| paint(Prominence::NonProminent, true, state, &theme);
            assert_eq!(selected(State::Rest).background, Some(current));
            assert_eq!(selected(State::Hovered).background, Some(hover));
            assert_eq!(selected(State::Hovered).overlay, None);
            let prominent = |state| paint(Prominence::Prominent, true, state, &theme);
            let (rest, hovered) = (prominent(State::Rest), prominent(State::Hovered));
            assert_eq!(rest.background, Some(crate::muted_colours(&theme).0));
            assert_eq!(hovered.background, rest.background);
            assert_eq!(hovered.overlay, Some(hover));
            assert_eq!(hovered.text, rest.text);
        }
    }
    #[test]
    fn solid_fill_resolution_uses_overlay_and_ignores_translucent_surfaces() {
        let mut shown = paint(Prominence::Prominent, true, State::Hovered, &Theme::light());
        shown.background = Some(Color::from_rgb(0.1, 0.1, 0.1));
        shown.overlay = Some(Color {
            a: 0.3,
            ..Color::WHITE
        });
        let solid = shown.solid().expect("a solid fill");
        assert!((solid.r - 0.37).abs() < 0.001);
        shown.background = Some(Color {
            a: 0.2,
            ..Color::BLACK
        });
        assert_eq!(shown.solid(), None);
        for theme in [Theme::light(), Theme::dark()] {
            let disabled = paint(Prominence::Prominent, true, State::Disabled, &theme);
            let fill = disabled.background.expect("the current fill");
            assert_eq!(fill.a, crate::muted_colours(&theme).0.a * 0.5);
            assert_eq!(disabled.solid(), None);
        }
    }

    #[test]
    fn optional_press_does_not_hide_a_press_down_action() {
        let button =
            NavigationButton::new(cosmic::widget::text("Section"), Prominence::Prominent, true)
                .on_press_down(())
                .on_press_maybe(None);
        assert!(button.on_press.is_none() && button.on_press_down.is_some());
        let button =
            NavigationButton::new(cosmic::widget::text("Section"), Prominence::Prominent, true)
                .on_press_maybe(None)
                .on_press_down(());
        assert!(button.on_press.is_none() && button.on_press_down.is_some());
    }

    /// The target is drawn on the entry's own edge, inside it: a focused
    /// entry is the same size and paints nothing outside its box, in the
    /// single and in the double outline
    #[test]
    fn the_keyboard_target_is_drawn_inside_the_entry() {
        use cosmic::iced::Point;
        use cosmic::iced::advanced::renderer::Headless;
        use cosmic::iced::runtime::user_interface::{Cache, UserInterface};
        struct Focus;
        impl Operation for Focus {
            fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
                f(self);
            }
            fn focusable(
                &mut self,
                _: Option<&cosmic::iced::advanced::widget::Id>,
                _: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                state.focus();
            }
        }
        for (prominence, current) in [
            (Prominence::NonProminent, false),
            (Prominence::NonProminent, true),
            (Prominence::Prominent, true),
        ] {
            let build = || -> Element<'static, ()> {
                cosmic::widget::container(
                    NavigationButton::new(cosmic::widget::text("Section"), prominence, current)
                        .width(Length::Fixed(80.0))
                        .on_press(()),
                )
                .center(Length::Fill)
                .into()
            };
            let draw = |focus: bool| {
                let mut renderer = renderer();
                let mut ui = UserInterface::build(
                    build(),
                    Size::new(120.0, 60.0),
                    Cache::default(),
                    &mut renderer,
                );
                if focus {
                    ui.operate(&renderer, &mut Focus);
                }
                ui.draw(
                    &mut renderer,
                    &Theme::dark(),
                    &renderer::Style::default(),
                    mouse::Cursor::Available(Point::new(1.0, 1.0)),
                );
                renderer
                    .screenshot(Size::new(120, 60), 1.0, Color::from_rgb(0.5, 0.5, 0.5))
                    .as_chunks::<4>()
                    .0
                    .to_vec()
            };
            let (rest, focused) = (draw(false), draw(true));
            assert_ne!(rest, focused, "{prominence:?} {current}: the target shows");
            // The entry's box, as the layout reports it
            let mut element = build();
            let mut tree = Tree::new(element.as_widget());
            let renderer = renderer();
            let node = element.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(120.0, 60.0)),
            );
            let entry = node.children()[0].bounds();
            assert_eq!(entry.width, 80.0, "no footprint added to the entry's width");
            let changed = (0..60 * 120)
                .filter(|n| rest[*n] != focused[*n])
                .map(|n| Point::new((n % 120) as f32 + 0.5, (n / 120) as f32 + 0.5))
                .collect::<Vec<_>>();
            assert!(!changed.is_empty());
            assert!(
                changed.iter().all(|p| entry.contains(*p)),
                "{prominence:?} {current}: every target pixel is inside the entry {entry:?}"
            );
            assert!(
                changed.iter().any(|p| p.x < entry.x + 1.0),
                "{prominence:?} {current}: it is on the entry's own edge"
            );
        }
    }

    #[test]
    fn native_focus_operation_updates_target_without_relayout() {
        let renderer = renderer();
        let mut element: Element<'_, ()> =
            NavigationButton::new(cosmic::widget::text("Section"), Prominence::Prominent, true)
                .on_press(())
                .into();
        let mut tree = Tree::new(element.as_widget());
        let limits = layout::Limits::new(Size::ZERO, Size::new(300.0, 100.0));
        let node = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits);
        let before = node.size();
        let focused = |element: &mut Element<'_, ()>, tree: &mut Tree| {
            let mut probe = crate::focus::FocusProbe::default();
            let layout = Layout::new(&node);
            element
                .as_widget_mut()
                .operate(tree, layout, &renderer, &mut probe);
            probe.focused_bounds()
        };
        assert_eq!(focused(&mut element, &mut tree), None);
        struct Focus;
        impl Operation for Focus {
            fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
                f(self);
            }
            fn focusable(
                &mut self,
                _: Option<&cosmic::iced::advanced::widget::Id>,
                _: Rectangle,
                state: &mut dyn operation::Focusable,
            ) {
                state.focus();
            }
        }
        element
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &renderer, &mut Focus);
        let entry = Layout::new(&node).bounds();
        assert_eq!(focused(&mut element, &mut tree), Some(entry));
        let after = element
            .as_widget_mut()
            .layout(&mut tree, &renderer, &limits)
            .size();
        assert_eq!(before, after);
    }
}
