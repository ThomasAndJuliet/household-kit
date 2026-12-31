// SPDX-License-Identifier: GPL-3.0-only

//! A tickbox or radio option row: a mark at the height of the first line,
//! wrapping words with an optional description underneath, inside one
//! [`Pressable`] with the same padding and wash.
//!
//! Both marks share their outline, muted active fill, faded disabled state and
//! sizing; they differ only in their corners and the glyph drawn inside them.

use crate::button::{fade, on_disabled_fill};
use crate::forward::untold;
use crate::look::page;
use crate::menu_parts::{RowContour, row_paint};
use crate::muted_colours;
use crate::pressable::{Pressable, Said, Ticks};
use crate::spacing::{SPACE_XXS, SPACE_XXXS, toggle_height};
use crate::text_style::TextStyle;
use cosmic::iced::advanced::renderer::Quad;
use cosmic::iced::advanced::svg;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer};
use cosmic::iced::{
    Alignment, Background, Border, Color, ContentFit, Length, Padding, Rectangle, Size,
};
use cosmic::{Element, Renderer, Theme, widget};
use std::sync::LazyLock;

/// The stroke width of an unticked box or unchosen circle, drawn inside its
/// edge (`Tickbox & Radio` drawing: 1.5 px inside stroke on an 18 × 18 mark).
const BORDER: f32 = 1.5;

/// The width of the indeterminate dash as a fraction of the mark's side
/// (`Tickbox & Radio` drawing: 10 px wide inside an 18 × 18 box).
const DASH_WIDTH_RATIO: f32 = 10.0 / 18.0;

/// The thickness of the indeterminate dash (`Tickbox & Radio` drawing: 2 px
/// tall, with 1 px rounded ends).
const DASH_HEIGHT: f32 = 2.0;

/// The diameter of a chosen radio's inner dot as a fraction of the mark's side
/// (`Tickbox & Radio` drawing: 6 × 6 dot inside an 18 × 18 circle).
const DOT_RATIO: f32 = 6.0 / 18.0;

/// The checkmark drawn inside a ticked box (`Tickbox & Radio` drawing: a
/// 12 × 8 stroke with 2 px round caps and join, centred on an 18 × 18 canvas).
const CHECK_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><path d="M4.5 9.3L7.6 12.4L13.5 5.8" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

static CHECK_HANDLE: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(CHECK_SVG));

/// Which mark stands beside the row's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A rounded square for a tickbox: off, on, or some.
    Box(Ticks),
    /// A circle for a radio option: chosen or not.
    Circle(bool),
}

impl Mark {
    fn is_active(self) -> bool {
        match self {
            Self::Box(ticks) => ticks != Ticks::Off,
            Self::Circle(chosen) => chosen,
        }
    }
}

/// The side of the mark: halfway between `Interface`'s `letter_sized()` and
/// `line()` (18 px at the default 14 px interface size, matching the
/// `Tickbox & Radio` drawing's 18 × 18 mark, scaling to 20 and 22 while
/// staying within one line of text).
fn mark_side() -> f32 {
    (f32::from(TextStyle::Interface.letter_sized()) + TextStyle::Interface.line()) / 2.0
}

/// The inset of a tickbox or radio row: centred vertically to [`toggle_height`]
/// on one line, and `SPACE_XXS` at each side for its wash and focus outline.
fn row_padding() -> Padding {
    let vertical = ((toggle_height() - TextStyle::Interface.line()) / 2.0).max(0.0);
    Padding::from([vertical, SPACE_XXS])
}

/// One tickbox or radio option row: `mark` aligned to the first line of
/// `words` (with optional `description` underneath), inside a [`Pressable`]
/// carrying `said` for assistive technology.
pub(crate) fn row<'a, Message: Clone + 'a>(
    words: String,
    description: Option<String>,
    mark: Mark,
    enabled: bool,
    on_press: Option<Message>,
    said: Said,
) -> Pressable<'a, Message> {
    let mark = widget::container(Element::new(MarkWidget {
        mark,
        enabled,
        side: mark_side(),
    }))
    .height(Length::Fixed(TextStyle::Interface.line()))
    .align_y(Alignment::Center);
    let label: Element<'a, Message> = untold(TextStyle::Interface.text(words));
    let text: Element<'a, Message> = match description {
        None => label,
        Some(description) => widget::column::with_capacity(2)
            .push(label)
            .push(untold(TextStyle::Caption.text(description)))
            .spacing(SPACE_XXXS)
            .into(),
    };
    let content = widget::row::with_capacity(2)
        .push(mark)
        .push(text)
        .spacing(SPACE_XXS)
        .into();
    let look = |state, theme: &Theme| row_paint(false, false, RowContour::Rounded, state, theme);
    Pressable::new(content, look)
        .padding(row_padding())
        .on_press_maybe(on_press)
        .said(said)
}

/// Draws either a tickbox or a radio mark: empty outline when inactive; muted
/// fill (faded when disabled) with its checkmark, dash or dot when active.
struct MarkWidget {
    mark: Mark,
    enabled: bool,
    side: f32,
}

impl<Message> Widget<Message, Theme, Renderer> for MarkWidget {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.side), Length::Fixed(self.side))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.side, self.side)
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // Tickbox uses the theme's extra-small corner radius (4 px, matching
        // the `Tickbox & Radio` drawing); radio is a full circle.
        let radius = match self.mark {
            Mark::Box(_) => theme.cosmic().corner_radii.radius_xs.into(),
            Mark::Circle(_) => (bounds.width / 2.0).into(),
        };
        if !self.mark.is_active() {
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: Border {
                        color: style.text_color,
                        width: BORDER,
                        radius,
                    },
                    snap: true,
                    ..Quad::default()
                },
                Background::Color(Color::TRANSPARENT),
            );
            return;
        }
        let (muted, on) = muted_colours(theme);
        let (fill, glyph) = if self.enabled {
            (muted, on)
        } else {
            let fill = fade(muted, page(theme));
            (fill, on_disabled_fill(fill))
        };
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    radius,
                    ..Border::default()
                },
                snap: true,
                ..Quad::default()
            },
            Background::Color(fill),
        );
        match self.mark {
            Mark::Box(Ticks::Some) => {
                let width = (bounds.width * DASH_WIDTH_RATIO).round();
                let dash = Rectangle {
                    x: bounds.x + ((bounds.width - width) / 2.0).round(),
                    y: bounds.y + ((bounds.height - DASH_HEIGHT) / 2.0).round(),
                    width,
                    height: DASH_HEIGHT,
                };
                renderer.fill_quad(
                    Quad {
                        bounds: dash,
                        border: Border {
                            radius: (DASH_HEIGHT / 2.0).into(),
                            ..Border::default()
                        },
                        snap: true,
                        ..Quad::default()
                    },
                    Background::Color(glyph),
                );
            }
            Mark::Box(Ticks::On) => {
                let check: Element<'_, Message> =
                    widget::svg::Svg::<Theme>::new(CHECK_HANDLE.clone())
                        .width(Length::Fixed(bounds.width))
                        .height(Length::Fixed(bounds.height))
                        .content_fit(ContentFit::Fill)
                        .symbolic(true)
                        .into();
                let glyph_style = renderer::Style {
                    icon_color: glyph,
                    ..*style
                };
                let node = layout::Node::new(bounds.size()).move_to(bounds.position());
                check.as_widget().draw(
                    &Tree::empty(),
                    renderer,
                    theme,
                    &glyph_style,
                    Layout::new(&node),
                    cursor,
                    viewport,
                );
            }
            Mark::Circle(true) => {
                let dot_side = (bounds.width * DOT_RATIO).round();
                let offset = ((bounds.width - dot_side) / 2.0).round();
                let dot = Rectangle {
                    x: bounds.x + offset,
                    y: bounds.y + offset,
                    width: dot_side,
                    height: dot_side,
                };
                renderer.fill_quad(
                    Quad {
                        bounds: dot,
                        border: Border {
                            radius: (dot_side / 2.0).into(),
                            ..Border::default()
                        },
                        snap: true,
                        ..Quad::default()
                    },
                    Background::Color(glyph),
                );
            }
            Mark::Box(Ticks::Off) | Mark::Circle(false) => {}
        }
    }
}
