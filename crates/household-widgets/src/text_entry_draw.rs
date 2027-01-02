// SPDX-License-Identifier: GPL-3.0-only

//! How the box is drawn (`text_entry.rs`). Iced's field draws the words and the caret where
//! nothing is selected, and the box draws all else.

use super::{State, TextEntry, field_ref, parts, words_box};
use crate::short_text_box::Span;
use crate::{kept, look};
use cosmic::iced::advanced::text::{Affinity, Paragraph as _, Renderer as _};
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{Layout, Renderer as _, Widget, mouse, renderer};
use cosmic::iced::widget::text_input;
use cosmic::iced::{Background, Border, Color, Point, Rectangle};
use cosmic::{Renderer, Theme};

/// The colours that Iced's field draws with: the box draws all but the words, where
/// nothing of them is selected, and the caret
pub(super) struct Paints {
    words: Color,
    placeholder: Color,
}

impl text_input::Catalog for Paints {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, (): &Self::Class<'_>, _: text_input::Status) -> text_input::Style {
        text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: self.placeholder,
            value: self.words,
            selection: Color::TRANSPARENT,
        }
    }
}

impl<M> TextEntry<'_, M> {
    /// Whether `point` is on what is selected
    pub(super) fn is_selected(
        &self,
        own: &State,
        span: Span,
        at: Layout<'_>,
        point: Point,
    ) -> bool {
        self.selected_boxes(own, span, words_box(at))
            .iter()
            .any(|part| part.x <= point.x && point.x < part.x + part.width)
    }

    /// The boxes of what is selected, in the room `within` of the words
    fn selected_boxes(&self, own: &State, span: Span, within: Rectangle) -> Vec<Rectangle> {
        let range = span.range();
        let end = |at: usize, affinity| (self.byte_shown(at), affinity);
        let (start, stop) = (
            end(range.start, Affinity::After),
            end(range.end, Affinity::Before),
        );
        if !span.selects() {
            return Vec::new();
        }
        (own.words.raw().highlight(0, start, stop).into_iter())
            .filter_map(|part| {
                let part = Rectangle {
                    x: within.x + part.x - own.scrolled,
                    y: within.y,
                    width: part.width,
                    height: within.height,
                };
                part.intersection(&within)
            })
            .collect()
    }

    /// The fill and the contour, the icon and the button, and the words. The contour is
    /// drawn inwards, so nothing moves as it gets thicker
    #[expect(clippy::too_many_arguments, reason = "a widget's `draw` has as many")]
    pub(super) fn paint(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let ([field, ends], Some([at, icon_at, button_at])) =
            (tree.children.as_slice(), parts(layout))
        else {
            return;
        };
        let own = tree.state.downcast_ref::<State>();
        let (state, bounds) = (field_ref(field), layout.bounds());
        let is_focused = state.is_focused();
        let is = match (is_focused, self.is_enabled && cursor.is_over(bounds)) {
            (true, _) => look::State::Focused,
            (false, true) => look::State::Hovered,
            (false, false) => look::State::Rest,
        };
        let is_behind = Self::is_behind(own);
        let look = self.look.behind(is_behind);
        let (mut border, mut fill) = (look.border(theme, is), look.fill(theme, is));
        // What the words stand on, also where that is not the box's own
        let mut ground = look::page(theme);
        if let Some(meaning) = self.meaning.filter(|_| self.is_enabled) {
            let tones = crate::meaning::tones(meaning, ground, theme);
            border.width = look.border(theme, look::State::Focused).width;
            (border.color, fill, ground) = (tones.contour, tones.fill, tones.fill);
        }
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border,
                snap: true,
                ..renderer::Quad::default()
            },
            fill,
        );
        let faded = look::disabled_text(theme);
        let words = match self.is_enabled {
            true => theme.cosmic().on_bg_color().into(),
            false => faded,
        };
        let inner = renderer::Style {
            text_color: words,
            icon_color: words,
            ..*style
        };
        let places = [icon_at, button_at];
        for ((end, tree), at) in self.ends.iter().zip(&ends.children).zip(places) {
            let end = end.as_widget();
            end.draw(tree, renderer, theme, &inner, at, cursor, viewport);
        }

        let span = self.span(state);
        let selects = span.selects() && (is_focused || own.keeps);
        let shows_a_caret = is_focused && !is_behind && !selects;
        if own.words.content().is_empty() || shows_a_caret {
            let paints = Paints {
                words,
                placeholder: match self.is_enabled {
                    true => placeholder(theme),
                    false => faded,
                },
            };
            let field: &dyn Widget<(), Paints, Renderer> = &self.field;
            let style = renderer::Style::default();
            let tree = &tree.children;
            if let Some(tree) = tree.first() {
                field.draw(tree, renderer, &paints, &style, at, cursor, viewport);
            }
            return;
        }
        let within = words_box(at);
        let place = Point::new(within.x - own.scrolled, within.y);
        let paragraph = own.words.raw();
        renderer.fill_paragraph(paragraph, place, words, at.bounds());
        if !selects {
            return;
        }
        let (selected_fill, selected) = match is_focused && !is_behind {
            true => kept::selection_colours(theme, words),
            false => kept::kept_selection_colours(theme, words, ground),
        };
        for part in self.selected_boxes(own, span, within) {
            // Over the words in their own colour
            renderer.with_layer(part, |renderer| {
                let quad = renderer::Quad {
                    bounds: part,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, selected_fill);
                renderer.fill_paragraph(paragraph, place, selected, part);
            });
        }
    }
}

/// The colour of a placeholder: the theme's for a text field
fn placeholder(theme: &Theme) -> Color {
    use cosmic::widget::text_input::StyleSheet;
    theme
        .active(&cosmic::theme::TextInput::Default)
        .placeholder_color
}
