// SPDX-License-Identifier: GPL-3.0-only

//! A gauge showing a [`Share`] of a whole, as a circular ring or a horizontal
//! bar ([`Gauge`]; section 7.4 of the widgets design).
//!
//! - **Ring** ([`Gauge::ring`]): line-sized (`20 px` at interface size 14,
//!   `3 px` stroke, `20 %` track, clockwise swept arc with round caps from
//!   12 o'clock). The ring is a symbolic SVG cached by whole percentage so it
//!   is generated at most once per step `0..=100`. With
//!   [`value_beside`](Gauge::value_beside) it shows `"62 %"` beside the ring
//!   and drops the value into the tooltip when width is tight.
//! - **Bar** ([`Gauge::bar`]): a rounded horizontal pill (`SPACE_XXS` high,
//!   `SPACE_XXXS` corner radius) that grows to fill its container.
//! - **Colour**: by default, a plain function of the share
//!   ([`Share::tone`]: accent below 75 %, warning from 75 %, failure from
//!   95 %); [`in_holders_colour`](Gauge::in_holders_colour) inherits the
//!   holder's ink instead.
//! - **Assistive technology**: exposed as `Role::Meter` with its name and
//!   percentage value.

use super::{
    Beside, IntoPart, Leaf, Level, Mistake, Part, Share, ShareTone, TextStyle, TipText, Unmeasured,
    Value, Width, leaf, measures, own_root, unnamed,
};
use crate::forward::{InChild, untold};
use crate::meaning;
use crate::spacing::{SPACE_XXS, SPACE_XXXS};
use cosmic::iced::advanced::widget::{Id, Operation, Tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, overlay, renderer, svg,
};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Border, ContentFit, Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// The form a [`Gauge`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Form {
    Ring,
    Bar,
}

/// A gauge showing a [`Share`] of a whole as a circular ring or a horizontal
/// bar.
///
/// ```
/// use household_widgets::view::{Gauge, Part, Share};
///
/// fn allowance<'a>(used: f64, total: f64) -> Option<Part<'a, ()>> {
///     Some(
///         Gauge::ring(Share::of(used, total)?, "Weekly allowance")
///             .value_beside()
///             .into(),
///     )
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Gauge<'a> {
    form: Form,
    share: Share,
    name: Cow<'a, str>,
    value_beside: bool,
    in_holders_colour: bool,
}

impl<'a> Gauge<'a> {
    /// A line-sized circular progress ring for `share`, called `name`.
    pub fn ring(share: Share, name: impl Into<Cow<'a, str>>) -> Self {
        Self {
            form: Form::Ring,
            share,
            name: name.into(),
            value_beside: false,
            in_holders_colour: false,
        }
    }

    /// A horizontal rounded progress bar for `share`, called `name`.
    pub fn bar(share: Share, name: impl Into<Cow<'a, str>>) -> Self {
        Self {
            form: Form::Bar,
            share,
            name: name.into(),
            value_beside: false,
            in_holders_colour: false,
        }
    }

    /// Shows the formatted percentage (`"62 %"`) beside a ring, dropping it
    /// into the tooltip when width is too tight for both. Ignored on a bar.
    pub fn value_beside(mut self) -> Self {
        self.value_beside = true;
        self
    }

    /// Draws the gauge in its holder's text/icon colour rather than colouring
    /// by the share's threshold.
    pub fn in_holders_colour(mut self) -> Self {
        self.in_holders_colour = true;
        self
    }

    /// The share this gauge shows.
    pub fn share(&self) -> Share {
        self.share
    }

    /// The name this gauge is called by assistive technology and tooltips.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Builds this gauge with no inner tooltip of its own, calling
    /// `on_hidden_value` during rendering whenever the formatted percentage is
    /// not drawn on screen (always for a plain ring or bar, and for a
    /// [`value_beside`](Self::value_beside) ring when width drops the value).
    pub(crate) fn into_part_reporting<Message: 'a>(
        self,
        on_hidden_value: impl Fn(&str) + 'a,
    ) -> Part<'a, Message> {
        let percent = self.share.percent();
        let tone = self.share.tone();
        let tip = format_value_tip(&self.name, percent);
        match self.form {
            Form::Ring => {
                let ring_only = leaf(RingLeaf {
                    percent,
                    tone,
                    in_holders_colour: self.in_holders_colour,
                    show_value: false,
                    suppress_tip: true,
                    name: self.name.clone(),
                })
                .telling_in(move |_, _, _| {
                    on_hidden_value(&tip);
                    None
                });
                if self.value_beside {
                    let with_value = leaf(RingLeaf {
                        percent,
                        tone,
                        in_holders_colour: self.in_holders_colour,
                        show_value: true,
                        suppress_tip: true,
                        name: self.name,
                    });
                    own_root([with_value], ring_only)
                } else {
                    ring_only
                }
            }
            Form::Bar => leaf(BarLeaf {
                fraction: Unmeasured(self.share.fraction()),
                percent,
                tone,
                in_holders_colour: self.in_holders_colour,
                suppress_tip: true,
                name: self.name,
            })
            .telling_in(move |_, _, _| {
                on_hidden_value(&tip);
                None
            }),
        }
    }
}

fn format_value_tip(name: &str, percent: u8) -> String {
    if name.trim().is_empty() {
        format!("{percent} %")
    } else {
        format!("{name}: {percent} %")
    }
}

impl<'a, Message: 'a> IntoPart<'a, Message> for Gauge<'a> {
    fn into_part(self) -> Part<'a, Message> {
        let percent = self.share.percent();
        let tone = self.share.tone();
        match self.form {
            Form::Ring => {
                let ring_only = RingLeaf {
                    percent,
                    tone,
                    in_holders_colour: self.in_holders_colour,
                    show_value: false,
                    suppress_tip: false,
                    name: self.name.clone(),
                };
                if self.value_beside {
                    let with_value = RingLeaf {
                        percent,
                        tone,
                        in_holders_colour: self.in_holders_colour,
                        show_value: true,
                        suppress_tip: false,
                        name: self.name,
                    };
                    own_root([leaf(with_value)], leaf(ring_only))
                } else {
                    leaf(ring_only)
                }
            }
            Form::Bar => leaf(BarLeaf {
                fraction: Unmeasured(self.share.fraction()),
                percent,
                tone,
                in_holders_colour: self.in_holders_colour,
                suppress_tip: false,
                name: self.name,
            }),
        }
    }
}

impl<'a, Message: 'a> From<Gauge<'a>> for Part<'a, Message> {
    fn from(gauge: Gauge<'a>) -> Self {
        gauge.into_part()
    }
}

/// ViewBox side of the generated ring SVG (matches the 20 px line-sized ring at
/// interface size 14, with 3 px stroke and 8.5 px centreline radius).
const RING_VIEWBOX: f32 = 20.0;
const RING_STROKE: f32 = 3.0;
const RING_CENTRE: f32 = RING_VIEWBOX / 2.0;
const RING_RADIUS: f32 = (RING_VIEWBOX - RING_STROKE) / 2.0;
/// Angular half-cap of a round-ended stroke along the ring centreline.
const RING_CAP_ANGLE: f32 = (RING_STROKE / 2.0) / RING_RADIUS;
/// Least visible clear gap (in viewBox px) between the two round ends of any
/// non-full ring (`1..=99 %`).
const RING_MIN_GAP: f32 = 2.5;
/// Least visible mark width (above 0 %) and least visible gap (below 100 %) on
/// a horizontal bar.
const BAR_MIN_MARK: f32 = 2.0;

thread_local! {
    /// Cached symbolic ring SVGs keyed by whole percentage `0..=100`.
    static RINGS: RefCell<HashMap<u8, svg::Handle>> = RefCell::default();
}

/// Builds the symbolic SVG markup for `percent` (`0..=100`): a 20 % track
/// circle and, when non-zero, a clockwise round-capped arc from 12 o'clock
/// shortened by its round ends so every non-full share leaves a visible gap
/// and every non-zero share shows a mark.
fn ring_svg_bytes(percent: u8) -> Vec<u8> {
    let clamped = percent.min(100);
    let track = format!(
        r##"<circle cx="{RING_CENTRE}" cy="{RING_CENTRE}" r="{RING_RADIUS}" fill="none" stroke="#000" stroke-opacity="0.2" stroke-width="{RING_STROKE}"/>"##
    );
    let arc = match clamped {
        0 => String::new(),
        100 => format!(
            r##"<circle cx="{RING_CENTRE}" cy="{RING_CENTRE}" r="{RING_RADIUS}" fill="none" stroke="#000" stroke-width="{RING_STROKE}"/>"##
        ),
        p => {
            let visual_max = TAU - RING_MIN_GAP / RING_RADIUS;
            let visual_sweep = ((f32::from(p) / 100.0) * TAU).min(visual_max);
            let path_sweep = visual_sweep - 2.0 * RING_CAP_ANGLE;
            let start_angle = RING_CAP_ANGLE;
            let start_x = RING_CENTRE + RING_RADIUS * start_angle.sin();
            let start_y = RING_CENTRE - RING_RADIUS * start_angle.cos();
            if path_sweep <= 0.0 {
                let cap_radius = RING_STROKE / 2.0;
                format!(
                    r##"<circle cx="{start_x:.3}" cy="{start_y:.3}" r="{cap_radius}" fill="#000"/>"##
                )
            } else {
                let end_angle = start_angle + path_sweep;
                let end_x = RING_CENTRE + RING_RADIUS * end_angle.sin();
                let end_y = RING_CENTRE - RING_RADIUS * end_angle.cos();
                let large_arc = u8::from(path_sweep > std::f32::consts::PI);
                format!(
                    r##"<path d="M {start_x:.3} {start_y:.3} A {RING_RADIUS} {RING_RADIUS} 0 {large_arc} 1 {end_x:.3} {end_y:.3}" fill="none" stroke="#000" stroke-width="{RING_STROKE}" stroke-linecap="round"/>"##
                )
            }
        }
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{RING_VIEWBOX}" height="{RING_VIEWBOX}" viewBox="0 0 {RING_VIEWBOX} {RING_VIEWBOX}">{track}{arc}</svg>"#
    )
    .into_bytes()
}

/// Returns the cached symbolic [`svg::Handle`] for `percent` (`0..=100`).
fn ring_svg(percent: u8) -> svg::Handle {
    let clamped = percent.min(100);
    let cached = RINGS.try_with(|map| {
        let mut map = map.try_borrow_mut().ok()?;
        Some(
            map.entry(clamped)
                .or_insert_with(|| svg::Handle::from_memory(ring_svg_bytes(clamped)))
                .clone(),
        )
    });
    cached
        .ok()
        .flatten()
        .unwrap_or_else(|| svg::Handle::from_memory(ring_svg_bytes(clamped)))
}

#[derive(Clone, Debug, Value)]
struct RingLeaf<'a> {
    percent: u8,
    tone: ShareTone,
    in_holders_colour: bool,
    show_value: bool,
    suppress_tip: bool,
    name: Cow<'a, str>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for RingLeaf<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let side = Length::Fixed(f32::from(TextStyle::Interface.line_sized()));
        let ring: Element<'a, Message> = untold(
            widget::svg::Svg::<Theme>::new(ring_svg(self.percent))
                .width(side)
                .height(side)
                .content_fit(ContentFit::Fill)
                .symbolic(true),
        );
        let content: Element<'a, Message> = if self.show_value {
            let label = untold(
                TextStyle::Interface
                    .text(format!("{} %", self.percent))
                    .wrapping(Wrapping::None),
            );
            widget::row::with_capacity(2)
                .push(ring)
                .push(label)
                .spacing(SPACE_XXS)
                .align_y(Alignment::Center)
                .into()
        } else {
            ring
        };
        Element::new(MeterWrap {
            id: Id::unique(),
            content,
            tone: (!self.in_holders_colour).then_some(self.tone),
            name: self.name.to_string(),
            percent: self.percent,
        })
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        if self.suppress_tip {
            return None;
        }
        if self.show_value {
            return said;
        }
        let own = format_value_tip(&self.name, self.percent);
        Some(TipText::lines([
            Some(own.as_str()),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        unnamed(Some(&self.name))
    }
}

/// Wraps the ring (or ring + value) to apply its [`ShareTone`] colour (when
/// colouring by value) and expose a `Role::Meter` node to assistive technology.
struct MeterWrap<'a, Message> {
    id: Id,
    content: Element<'a, Message>,
    tone: Option<ShareTone>,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    name: String,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    percent: u8,
}

impl<Message> Widget<Message, Theme, Renderer> for MeterWrap<'_, Message> {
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
        let tinted;
        let active_style = match self.tone {
            Some(tone) => {
                let colour = meaning::share_colour(tone, meaning::window_ground(theme), theme);
                tinted = renderer::Style {
                    icon_color: colour,
                    text_color: colour,
                    scale_factor: style.scale_factor,
                };
                &tinted
            }
            None => style,
        };
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            active_style,
            layout,
            cursor,
            viewport,
        );
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        meter_a11y(layout.bounds(), &self.id, &self.name, self.percent)
    }
}

#[derive(Clone, Debug, Value)]
struct BarLeaf<'a> {
    fraction: Unmeasured<f64>,
    percent: u8,
    tone: ShareTone,
    in_holders_colour: bool,
    suppress_tip: bool,
    name: Cow<'a, str>,
}

impl<'a, Message: 'a> Leaf<'a, Message> for BarLeaf<'a> {
    fn view(&self, _: Level) -> Element<'a, Message> {
        Element::new(BarWidget {
            id: Id::unique(),
            fraction: self.fraction.0,
            tone: (!self.in_holders_colour).then_some(self.tone),
            name: self.name.to_string(),
            percent: self.percent,
        })
    }

    fn tip(&self, _: Level, _: f32, said: Option<TipText>) -> Option<TipText> {
        if self.suppress_tip {
            return None;
        }
        let own = format_value_tip(&self.name, self.percent);
        Some(TipText::lines([
            Some(own.as_str()),
            said.as_ref().and_then(TipText::words),
        ]))
    }

    fn mistakes(&self, _: &Beside) -> Vec<Mistake> {
        unnamed(Some(&self.name))
    }

    fn width(&self) -> Width {
        Width::shrinks_to(measures::RAIL).and_grows()
    }
}

struct BarWidget {
    id: Id,
    fraction: f64,
    tone: Option<ShareTone>,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    name: String,
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    percent: u8,
}

impl<Message> Widget<Message, Theme, Renderer> for BarWidget {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(SPACE_XXS))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let width = if limits.max().width.is_finite() {
            limits.max().width
        } else {
            measures::LABEL.pixels()
        };
        layout::Node::new(limits.resolve(
            Length::Fill,
            Length::Fixed(SPACE_XXS),
            Size::new(width, SPACE_XXS),
        ))
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let radius = [SPACE_XXXS; 4].into();
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    radius,
                    ..Default::default()
                },
                ..Default::default()
            },
            meaning::track_colour(theme),
        );
        let fill_width = if self.fraction <= 0.0 {
            0.0
        } else if self.fraction >= 1.0 {
            bounds.width
        } else {
            let raw = bounds.width * self.fraction as f32;
            let max_under_full = (bounds.width - BAR_MIN_MARK).max(0.0);
            raw.clamp(BAR_MIN_MARK.min(max_under_full), max_under_full)
        };
        if fill_width > 0.0 {
            let colour = match self.tone {
                Some(tone) => meaning::share_colour(tone, meaning::window_ground(theme), theme),
                None => style.text_color,
            };
            let fill_radius = (fill_width / 2.0).min(SPACE_XXXS);
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        width: fill_width,
                        ..bounds
                    },
                    border: Border {
                        radius: [fill_radius; 4].into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                colour,
            );
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        meter_a11y(layout.bounds(), &self.id, &self.name, self.percent)
    }
}

#[cfg(feature = "a11y")]
fn meter_a11y(bounds: Rectangle, id: &Id, name: &str, percent: u8) -> iced_accessibility::A11yTree {
    use iced_accessibility::accesskit::{Node, Rect, Role};
    let mut node = Node::new(Role::Meter);
    node.set_bounds(Rect::new(
        f64::from(bounds.x),
        f64::from(bounds.y),
        f64::from(bounds.x + bounds.width),
        f64::from(bounds.y + bounds.height),
    ));
    if !name.trim().is_empty() {
        node.set_label(name.to_owned());
    }
    node.set_min_numeric_value(0.0);
    node.set_max_numeric_value(100.0);
    node.set_numeric_value(f64::from(percent));
    node.set_value(format!("{percent} %"));
    iced_accessibility::A11yTree::leaf(node, id.clone())
}

#[cfg(test)]
mod tests {
    use super::super::{check, stages};
    use super::*;
    use crate::test_renderer::renderer;
    use crate::window::fixture::Mounted;
    use std::time::Instant;

    #[test]
    fn the_gauge_leaves_may_be_kept_by_value() {
        let renderer = renderer();
        let share = Share::of(62.0, 100.0).expect("share");
        for show_value in [false, true] {
            let ring = RingLeaf {
                percent: share.percent(),
                tone: share.tone(),
                in_holders_colour: false,
                show_value,
                suppress_tip: false,
                name: Cow::Borrowed("Context"),
            };
            assert_eq!(check::<(), _>(&ring, &renderer), []);
        }
        let bar = BarLeaf {
            fraction: Unmeasured(share.fraction()),
            percent: share.percent(),
            tone: share.tone(),
            in_holders_colour: false,
            suppress_tip: false,
            name: Cow::Borrowed("Weekly limit"),
        };
        assert_eq!(check::<(), _>(&bar, &renderer), []);
    }

    // With value_beside, wide room shows ring + "62 %" (stage 0) and narrow
    // room drops the value down to the 20 px ring alone (stage 1), carrying
    // the value in the tip.
    #[test]
    fn value_beside_drops_to_ring_alone_in_narrow_room() {
        let share = Share::of(62.0, 100.0).expect("share");
        let gauge = || -> Part<'_, ()> {
            Gauge::ring(share, "Weekly allowance")
                .value_beside()
                .named("g")
        };
        let view = stages(Vec::<Part<'_, ()>>::new(), gauge());
        let renderer = renderer();
        assert_eq!(view.problems(&renderer, Size::new(120.0, 40.0)), []);
        assert_eq!(view.problems(&renderer, Size::new(28.0, 40.0)), []);

        let wide_shown = view.shown(&renderer, Size::new(120.0, 40.0));
        let wide_part = wide_shown
            .parts()
            .into_iter()
            .find(|p| p.path == "g")
            .expect("wide g");
        assert_eq!(wide_part.stage, Some(0));
        assert!(wide_part.bounds.width > 40.0);

        let narrow_shown = view.shown(&renderer, Size::new(28.0, 40.0));
        let narrow_part = narrow_shown
            .parts()
            .into_iter()
            .find(|p| p.path == "g")
            .expect("narrow g");
        assert_eq!(narrow_part.stage, Some(1));
        assert_eq!(narrow_part.bounds.height, 20.0);

        let ring_only = RingLeaf {
            percent: 62,
            tone: ShareTone::Accent,
            in_holders_colour: false,
            show_value: false,
            suppress_tip: false,
            name: Cow::Borrowed("Weekly allowance"),
        };
        assert_eq!(
            Leaf::<()>::tip(&ring_only, Level::Preferred, 20.0, None)
                .as_ref()
                .and_then(TipText::words),
            Some("Weekly allowance: 62 %")
        );
    }

    // Drawing test (section 9): the ring at 0, 62 and 100 %.
    // At 0 % only the faint 20 % track is drawn (uniform across quadrants).
    // At 62 % the arc covers 12 o'clock, 3 o'clock and 6 o'clock strongly while
    // 10:30 o'clock remains faint track. At 100 % all four quarters are strong.
    #[test]
    fn ring_draws_track_at_0_arc_at_62_and_full_circle_at_100() {
        let draw_ring = |percent: f64| -> Vec<u8> {
            let share = Share::of(percent, 100.0).expect("share");
            let view = move || -> Element<'static, ()> {
                stages(
                    Vec::<Part<'static, ()>>::new(),
                    Gauge::ring(share, "Context").into_part(),
                )
                .into()
            };
            let mut window = Mounted::new(Size::new(20.0, 20.0));
            window.frame(&view, Instant::now());
            window.drawn(&view)
        };

        let bg_diff = |rgba: &[u8], x: usize, y: usize| -> i32 {
            // Centre pixel (10, 10) is inside the hollow ring and shows pure background.
            let centre = (10 * 20 + 10) * 4;
            let at = (y * 20 + x) * 4;
            (0..3)
                .map(|c| (i32::from(rgba[at + c]) - i32::from(rgba[centre + c])).abs())
                .sum()
        };
        // Max colour difference against background in a 3x3 patch around a point on the ring.
        let sample_patch = |rgba: &[u8], cx: usize, cy: usize| -> i32 {
            let mut peak = 0;
            for dy in 0..3 {
                for dx in 0..3 {
                    peak = peak.max(bg_diff(rgba, cx + dx - 1, cy + dy - 1));
                }
            }
            peak
        };

        let ring_0 = draw_ring(0.0);
        let ring_62 = draw_ring(62.0);
        let ring_100 = draw_ring(100.0);

        // Points along the r=8.5 ring on the 20x20 canvas:
        // 3 o'clock = (18, 10), 6 o'clock = (10, 18), 10:30 o'clock = (4, 4).
        let (r0_3, r0_6, r0_1030) = (
            sample_patch(&ring_0, 18, 10),
            sample_patch(&ring_0, 10, 18),
            sample_patch(&ring_0, 4, 4),
        );
        // 0 %: faint track present everywhere, uniform, well below full ink.
        assert!(
            r0_3 > 10 && r0_6 > 10 && r0_1030 > 10,
            "0% track missing: {r0_3} {r0_6} {r0_1030}"
        );

        let (r62_3, r62_6, r62_1030) = (
            sample_patch(&ring_62, 18, 10),
            sample_patch(&ring_62, 10, 18),
            sample_patch(&ring_62, 4, 4),
        );
        // 62 %: strong arc at 3 and 6 o'clock; faint track only at 10:30 o'clock.
        assert!(
            r62_3 > r0_3 * 2,
            "62% arc missing at 3 o'clock: {r62_3} vs {r0_3}"
        );
        assert!(
            r62_6 > r0_6 * 2,
            "62% arc missing at 6 o'clock: {r62_6} vs {r0_6}"
        );
        assert!(
            r62_1030 < r62_3 / 2,
            "62% should not fill 10:30 o'clock: {r62_1030} vs {r62_3}"
        );

        let (r100_3, r100_6, r100_1030) = (
            sample_patch(&ring_100, 18, 10),
            sample_patch(&ring_100, 10, 18),
            sample_patch(&ring_100, 4, 4),
        );
        // 100 %: strong full circle everywhere, including 10:30 o'clock.
        assert!(r100_3 > r0_3 * 2 && r100_6 > r0_6 * 2 && r100_1030 > r0_1030 * 2);
    }

    // Below 100 % there is always a visible gap (95 % and 99 % differ clearly
    // from 100 %), and above 0 % always a visible mark (1 % differs clearly
    // from 0 %), on both rings and bars.
    #[test]
    fn the_picture_of_95_differs_from_100_and_1_from_0() {
        let draw_ring = |percent: f64| -> Vec<u8> {
            let share = Share::of(percent, 100.0).expect("share");
            let view = move || -> Element<'static, ()> {
                stages(
                    Vec::<Part<'static, ()>>::new(),
                    Gauge::ring(share, "Context").into_part(),
                )
                .into()
            };
            let mut window = Mounted::new(Size::new(20.0, 20.0));
            window.frame(&view, Instant::now());
            window.drawn(&view)
        };
        let pixel_diff = |a: &[u8], b: &[u8]| -> i32 {
            a.as_chunks::<4>()
                .0
                .iter()
                .zip(b.as_chunks::<4>().0)
                .map(|(pa, pb)| {
                    (0..3)
                        .map(|c| (i32::from(pa[c]) - i32::from(pb[c])).abs())
                        .sum::<i32>()
                })
                .max()
                .unwrap_or(0)
        };

        let ring_0 = draw_ring(0.0);
        let ring_1 = draw_ring(1.0);
        let ring_95 = draw_ring(95.0);
        let ring_99 = draw_ring(99.6);
        let ring_100 = draw_ring(100.0);

        // 1 % draws a clear mark over the 0 % track (not just anti-aliasing noise).
        assert!(
            pixel_diff(&ring_1, &ring_0) > 80,
            "1 % ring must show a visible mark over 0 %: max diff = {}",
            pixel_diff(&ring_1, &ring_0)
        );
        // 95 % and 99.6 % (99 %) leave a visible gap compared to the full 100 % ring.
        assert!(
            pixel_diff(&ring_95, &ring_100) > 80,
            "95 % ring must show a visible gap compared to 100 %: max diff = {}",
            pixel_diff(&ring_95, &ring_100)
        );
        assert!(
            pixel_diff(&ring_99, &ring_100) > 80,
            "99.6 % ring must show a visible gap compared to 100 %: max diff = {}",
            pixel_diff(&ring_99, &ring_100)
        );

        let draw_bar = |percent: f64| -> Vec<u8> {
            let share = Share::of(percent, 100.0).expect("share");
            let view = move || -> Element<'static, ()> {
                stages(
                    Vec::<Part<'static, ()>>::new(),
                    Gauge::bar(share, "Weekly limit").into_part(),
                )
                .into()
            };
            let mut window = Mounted::new(Size::new(100.0, 8.0));
            window.frame(&view, Instant::now());
            window.drawn(&view)
        };
        assert!(pixel_diff(&draw_bar(0.4), &draw_bar(0.0)) > 80);
        assert!(pixel_diff(&draw_bar(99.6), &draw_bar(100.0)) > 80);

        // Ring scales with interface size (20, 22, 24 px).
        for (size, expected) in [
            (super::super::InterfaceSize::Fourteen, 20.0),
            (super::super::InterfaceSize::Sixteen, 22.0),
            (super::super::InterfaceSize::Eighteen, 24.0),
        ] {
            let _size = crate::text_style::tests::WithInterfaceSize::set(size);
            let share = Share::of(62.0, 100.0).expect("share");
            let view = stages(
                Vec::<Part<'_, ()>>::new(),
                Gauge::ring(share, "Context").named("r"),
            );
            let r = super::super::part_tests::named(
                &view.shown(&renderer(), Size::new(100.0, 40.0)).boxes(),
                "r",
            );
            assert_eq!(r.height, expected, "{size:?}");
        }
    }

    #[cfg(feature = "a11y")]
    #[test]
    fn assistive_technology_is_given_a_meter_with_its_value() {
        use cosmic::iced::advanced::widget::Tree;
        use cosmic::iced::advanced::{Layout, layout};
        use iced_accessibility::accesskit::Role;

        for gauge in [
            Gauge::ring(Share::of(62.0, 100.0).expect("share"), "Weekly allowance").value_beside(),
            Gauge::bar(Share::of(62.0, 100.0).expect("share"), "Weekly allowance"),
        ] {
            let mut element: Element<'_, ()> =
                stages(Vec::<Part<'_, ()>>::new(), gauge.into_part()).into();
            let mut tree = Tree::new(&element);
            tree.diff(&mut element);
            let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 40.0));
            let node = element
                .as_widget_mut()
                .layout(&mut tree, &renderer(), &limits);
            let told = element.as_widget().a11y_nodes(
                Layout::new(&node),
                &tree,
                mouse::Cursor::Unavailable,
            );
            let nodes: Vec<_> = told
                .root()
                .iter()
                .chain(told.children())
                .map(|n| n.node().clone())
                .collect();
            let meter = nodes
                .iter()
                .find(|n| n.role() == Role::Meter)
                .expect("meter node");
            assert_eq!(meter.label(), Some("Weekly allowance"));
            assert_eq!(meter.min_numeric_value(), Some(0.0));
            assert_eq!(meter.max_numeric_value(), Some(100.0));
            assert_eq!(meter.numeric_value(), Some(62.0));
            assert_eq!(meter.value(), Some("62 %"));
        }
    }
}
