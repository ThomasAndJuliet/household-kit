// SPDX-License-Identifier: GPL-3.0-only

//! Native conjoined choices for forms.
//!
//! The bar is a toggle, so it is [`TOGGLE_HEIGHT`] (26 px) tall, not a
//! button's height (Juliet, 22 Nov 2026: "Let's go for 26px for
//! everything"). Its [`OUTLINE`] is drawn by the bar inside its own edge
//! and takes no layout room (household padding system: "the iced approach
//! of considering the border as drawn inside the box"): the native parts are
//! laid out one outline's width inside the bar, so a chosen end part's fill
//! meets the outline and the outline never covers a part's fill or its
//! keyboard focus, which libcosmic draws on the part's own edge. The chosen
//! part is the muted accent with its label semibold, and every part is
//! measured in both weights, so choosing one moves nothing.

use cosmic::iced::advanced::clipboard::DndDestinationRectangles;
use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Alignment, Border, Color, Event, Length, Point, Rectangle, Size, Vector};
use cosmic::widget::icon::{self, Icon};
use cosmic::widget::segmented_button::{
    Entity, HorizontalSegmentedButton, SingleSelect, SingleSelectModel, StyleSheet,
};
use cosmic::{Element, Renderer, Theme, theme, widget};

use crate::hover_card::{TEXT_MIN_WIDTH, hover_box_owned};
use crate::layout::{self as household_layout, AnchorCandidate, Side};
use crate::menu::measured_width;
use crate::spacing::TOGGLE_HEIGHT;
use crate::window::Owner;
use crate::{TIP_WIDTH, Tip, muted_colours, tooltip_with};

/// Every toggle's height ([`TOGGLE_HEIGHT`], 26 px), not a button's: "Let's
/// go for 26px for everything" (Juliet, 22 Nov 2026)
const HEIGHT: u16 = TOGGLE_HEIGHT as u16;
const TEXT_SIZE: f32 = 14.0;
const ICON_SIZE: u16 = 16;
/// The stroke round the bar, inside its edge: a line, not a layout size
pub const OUTLINE: f32 = 1.0;

/// One choice in a bar. A missing message disables activation.
pub struct Choice<M> {
    pub label: String,
    pub icon: Option<Icon>,
    pub message: Option<M>,
    pub tip: Option<String>,
}

/// A single-selection control. Supply the same `part_width` and `reserve_icon`
/// to align the segment edges and labels of neighbouring bars. With no width
/// supplied, the widest choice sets the preferred width of each segment.
/// Alt+H on a focused bar opens the reasons for its unavailable choices.
pub fn view<'a, M: Clone + 'static>(
    choices: Vec<Choice<M>>,
    selected: Option<usize>,
    part_width: Option<f32>,
    reserve_icon: bool,
    text_size: f32,
) -> Element<'a, M> {
    if choices.is_empty() {
        return widget::Space::new().width(0).height(HEIGHT).into();
    }

    Element::new(Control::new(
        choices,
        selected,
        part_width,
        reserve_icon,
        text_size,
    ))
}

fn label_width(text: &str, text_size: f32) -> f32 {
    measured_width(text, text_size, cosmic::font::default()).max(measured_width(
        text,
        text_size,
        cosmic::font::semibold(),
    ))
}

/// Width for a full label in either font weight, including the theme's insets
/// and, when reserved, the icon and gap.
pub fn preferred_part_width(label: &str, has_icon_slot: bool, text_size: f32) -> f32 {
    let spacing = theme::spacing();
    let icon_slot = if has_icon_slot {
        f32::from(ICON_SIZE) + f32::from(spacing.space_xxs)
    } else {
        0.0
    };
    2.0 * f32::from(spacing.space_s) + icon_slot + label_width(label, valid_text_size(text_size))
}

fn valid_text_size(text_size: f32) -> f32 {
    if text_size.is_finite() && text_size > 0.0 {
        text_size
    } else {
        TEXT_SIZE
    }
}

fn tip_content<M: 'static>(text: String, text_size: f32) -> Element<'static, M> {
    widget::container(
        widget::text(text)
            .size(text_size)
            .wrapping(cosmic::iced::widget::text::Wrapping::WordOrGlyph),
    )
    .max_width(TIP_WIDTH)
    .into()
}

fn tip_target<M: 'static>(text: Option<String>, text_size: f32) -> Element<'static, M> {
    let space = widget::Space::new()
        .width(Length::Fill)
        .height(Length::Fill);
    match text {
        Some(text) => tooltip_with(
            space,
            Tip::new(text.clone(), move || tip_content(text.clone(), text_size)),
            widget::tooltip::Position::Bottom,
        ),
        None => space.into(),
    }
}

fn keyboard_help<M: 'static>(id: Id, text: String, text_size: f32) -> Element<'static, M> {
    let content = household_layout::child(move |_| tip_content(text.clone(), text_size))
        .minimum_width(|_, preferred| preferred.width.min(TEXT_MIN_WIDTH));
    hover_box_owned(
        Owner::Legacy,
        id,
        widget::Space::new().into(),
        content,
        [Side::Below, Side::Above]
            .into_iter()
            .map(|side| AnchorCandidate::new(side, household_layout::Alignment::CenterBounded))
            .collect(),
    )
}

struct Control<M> {
    model: SingleSelectModel,
    icons: Vec<(Entity, Icon)>,
    tips: Vec<Element<'static, M>>,
    disabled_reasons: String,
    keyboard_help: Element<'static, M>,
    part_width: f32,
    text_size: f32,
    icon_minimum_width: f32,
    inset: u16,
    gap: u16,
    can_activate: bool,
    icons_fit: bool,
}

impl<M: Clone + 'static> Control<M> {
    fn new(
        choices: Vec<Choice<M>>,
        selected: Option<usize>,
        part_width: Option<f32>,
        reserve_icon: bool,
        text_size: f32,
    ) -> Self {
        let part_width = part_width.filter(|width| width.is_finite() && *width >= 0.0);
        let text_size = valid_text_size(text_size);
        let spacing = theme::spacing();
        let inset = spacing.space_s;
        let gap = spacing.space_xxs;
        let has_icon_slot = reserve_icon || choices.iter().any(|choice| choice.icon.is_some());
        let preferred_width = choices
            .iter()
            .map(|choice| preferred_part_width(&choice.label, has_icon_slot, text_size))
            .fold(0.0, f32::max);
        let empty_icon = reserve_icon
            .then(|| icon::icon(icon::from_raster_pixels(1, 1, &[0, 0, 0, 0][..])).size(ICON_SIZE));
        let mut model = SingleSelectModel::default();
        let mut tips = Vec::with_capacity(choices.len());
        let mut icons = Vec::new();
        let mut disabled_reasons = Vec::new();
        let mut can_activate = false;
        for (index, choice) in choices.into_iter().enumerate() {
            let icon = choice
                .icon
                .map(|icon| icon.size(ICON_SIZE))
                .or_else(|| empty_icon.clone());
            let enabled = choice.message.is_some();
            if !enabled && let Some(reason) = &choice.tip {
                disabled_reasons.push(format!("{}\n{reason}", choice.label));
            }
            // Insertion order gives each index the same native entity on rebuild.
            let id = model.insert().text(choice.label).id();
            if let Some(icon) = icon {
                model.icon_set(id, icon.clone());
                icons.push((id, icon));
            }
            can_activate |= enabled;
            model.enable(id, enabled);
            if let Some(message) = choice.message {
                model.data_set(id, message);
            }
            if selected == Some(index) {
                model.activate(id);
            }
            tips.push(tip_target(choice.tip, text_size));
        }
        Self {
            model,
            icons,
            tips,
            disabled_reasons: disabled_reasons.join("\n\n"),
            keyboard_help: widget::Space::new().into(),
            part_width: part_width.unwrap_or_else(|| preferred_width.ceil()),
            text_size,
            // Adding the icon slots must leave every label readable in full.
            icon_minimum_width: preferred_width,
            inset,
            gap,
            can_activate,
            icons_fit: true,
        }
    }
    fn native(
        &self,
        tree: Option<&Tree>,
        width: f32,
    ) -> HorizontalSegmentedButton<'_, SingleSelect, Entity> {
        let inset = (width / (2.0 * self.model.len() as f32)) as u16;
        let inset = self.inset.min(inset);
        let only = self.model.len() == 1;
        let mut control = widget::segmented_control::horizontal(&self.model)
            .width(Length::Fill)
            // The parts, inside the bar's outline
            .button_height(HEIGHT - 2 * OUTLINE as u16)
            .minimum_button_width(0)
            .button_alignment(Alignment::Start)
            .button_padding([inset, 0, inset, 0])
            .button_spacing(self.gap)
            .font_active(cosmic::font::semibold())
            .font_size(self.text_size)
            .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
            // Paint separators inside the allocated width. Native horizontal
            // dividers add a pixel to each stride after dividing the width.
            .dividers(false)
            .style(theme::SegmentedButton::Custom(Box::new(move |theme| {
                let mut look = theme.horizontal(&theme::SegmentedButton::Control);
                let (fill, on_fill) = muted_colours(theme);
                look.active.background = Some(fill.into());
                look.active.text_color = on_fill;
                look.hover.background = Some(Color::from(theme.cosmic().icon_button.hover).into());
                look.pressed.background =
                    Some(Color::from(theme.cosmic().icon_button.pressed).into());
                look.hover.text_color = look.inactive.text_color;
                look.pressed.text_color = look.inactive.text_color;
                // The bar draws its own outline, round the parts
                look.border.width = 0.0;
                if only {
                    for status in [
                        &mut look.active,
                        &mut look.inactive,
                        &mut look.hover,
                        &mut look.pressed,
                    ] {
                        status.first.border.radius = look.border.radius;
                    }
                }
                look
            })));
        if self.can_activate {
            control = control.on_activate(|entity| entity);
        }
        if let Some(id) = tree.and_then(|tree| tree.id.clone()) {
            control.set_id(id);
        }
        control
    }

    fn fit_icons(&mut self, segment_width: f32) {
        let fits = segment_width >= self.icon_minimum_width;
        if self.icons_fit != fits {
            self.icons_fit = fits;
            for (entity, icon) in &self.icons {
                if fits {
                    self.model.icon_set(*entity, icon.clone());
                } else {
                    self.model.icon_remove(*entity);
                }
            }
        }
    }
}

impl<M: Clone + 'static> Widget<M, Theme, Renderer> for Control<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Self>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.text_size)
    }

    fn children(&self) -> Vec<Tree> {
        let native = self.native(None, f32::INFINITY);
        let mut tips = Tree::empty();
        tips.children = self
            .tips
            .iter()
            .map(|tip| Tree::new(tip.as_widget()))
            .collect();
        vec![
            Tree::new(&native as &dyn Widget<Entity, Theme, Renderer>),
            tips,
            Tree::empty(),
        ]
    }

    fn diff(&mut self, tree: &mut Tree) {
        let native_tree = &mut tree.children[0];
        let mut native = self.native(Some(native_tree), f32::INFINITY);
        let old_size = tree.state.downcast_mut::<f32>();
        if *old_size != self.text_size {
            // The native paragraph cache keys on label and font. Recreate
            // its state when the size changes so unchanged labels reshape.
            *native_tree = Tree::new(&native as &dyn Widget<Entity, Theme, Renderer>);
            *old_size = self.text_size;
        }
        native.diff(native_tree);
        tree.children[1].diff_children(&mut self.tips);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(f32::from(HEIGHT)))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let count = self.model.len() as f32;
        let height = f32::from(HEIGHT);
        let preferred = Size::new((self.part_width * count).min(f32::MAX), height);
        let size = limits.resolve(Length::Shrink, self.size().height, preferred);
        self.fit_icons(size.width / count);

        // The parts inside the outline, which takes no room of the bar's
        let inner = Size::new(
            (size.width - 2.0 * OUTLINE).max(0.0),
            (size.height - 2.0 * OUTLINE).max(0.0),
        );
        let native_tree = &mut tree.children[0];
        let mut native = self.native(Some(native_tree), inner.width);
        native.diff(native_tree);
        let control = native
            .layout(native_tree, renderer, &layout::Limits::new(inner, inner))
            .move_to(Point::new(OUTLINE, OUTLINE));
        // The bar is the parts and its outline round them; a bar given no
        // room has no parts and no outline
        let size = if control.size().width > 0.0 {
            Size::new(control.size().width + 2.0 * OUTLINE, size.height)
        } else {
            size
        };

        // The drag hook reports visible rectangles in model order, including
        // disabled segments, without entity IDs. Positional matching relies
        // on that order and the zero minimum width keeping pagination off.
        // This scratch list stays local to layout.
        let mut geometry = DndDestinationRectangles::new();
        native.drag_destinations(native_tree, Layout::new(&control), renderer, &mut geometry);
        let mut children = Vec::with_capacity(1 + self.tips.len());
        children.push(control);
        let last = geometry.as_ref().len().saturating_sub(1);
        for (index, destination) in geometry.as_ref().iter().enumerate() {
            let bounds = &destination.rectangle;
            // The tooltip source is a filling Space. Its tree has no layout
            // state and shares the segment's rectangle, reaching out over the
            // outline to the bar's edge, so the parts' regions tile the bar.
            let start = if index == 0 { 0.0 } else { bounds.x as f32 };
            let end = if index == last {
                size.width
            } else {
                (bounds.x + bounds.width) as f32
            };
            let start = start.clamp(0.0, size.width);
            let end = end.clamp(start, size.width);
            children.push(
                layout::Node::new(Size::new(end - start, size.height))
                    .move_to(Point::new(start, 0.0)),
            );
        }
        if !self.disabled_reasons.is_empty()
            && let Some(id) = native_tree.id.clone()
        {
            self.keyboard_help = keyboard_help(id, self.disabled_reasons.clone(), self.text_size);
        }
        tree.children[2].diff(self.keyboard_help.as_widget_mut());
        layout::Node::with_children(size, children)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let native_tree = &mut tree.children[0];
        self.native(Some(native_tree), layout.child(0).bounds().width)
            .operate(native_tree, layout.child(0), renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let native_tree = &mut tree.children[0];
        let mut activated = Vec::new();
        let mut native_shell = Shell::new(&mut activated);
        self.native(Some(native_tree), layout.child(0).bounds().width)
            .update(
                native_tree,
                event,
                layout.child(0),
                cursor,
                renderer,
                clipboard,
                &mut native_shell,
                viewport,
            );
        crate::window::forward_status(&native_shell, shell);
        for entity in activated {
            // A native focus may outlive an availability change.
            if let Some(message) = self.model.data::<M>(entity) {
                shell.publish(message.clone());
            }
        }

        for ((tip, tip_tree), region) in self
            .tips
            .iter_mut()
            .zip(&mut tree.children[1].children)
            .zip(layout.children().skip(1))
        {
            tip.as_widget_mut().update(
                tip_tree, event, region, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let native_tree = &tree.children[0];
        self.native(Some(native_tree), layout.child(0).bounds().width)
            .mouse_interaction(native_tree, layout.child(0), cursor, viewport, renderer)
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
        use cosmic::iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let native_tree = &tree.children[0];
        let native = self.native(Some(native_tree), layout.child(0).bounds().width);
        renderer.with_layer(clip, |renderer| {
            native.draw(
                native_tree,
                renderer,
                theme,
                style,
                layout.child(0),
                cursor,
                viewport,
            );
            let divider: Color = theme.cosmic().small_widget_divider().into();
            let mut wash: Color = theme.current_container().component.base.into();
            wash.a = 0.6;
            let radius = theme.cosmic().corner_radii.radius_xl;
            let last = self.model.len() - 1;
            let mut prev_active = false;
            for (index, (entity, region)) in
                self.model.iter().zip(layout.children().skip(1)).enumerate()
            {
                let bounds = region.bounds();
                if !self.model.is_enabled(entity) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border {
                                radius: [
                                    if index == 0 { radius[0] } else { 0.0 },
                                    if index == last { radius[1] } else { 0.0 },
                                    if index == last { radius[2] } else { 0.0 },
                                    if index == 0 { radius[3] } else { 0.0 },
                                ]
                                .into(),
                                ..Default::default()
                            },
                            shadow: Default::default(),
                            snap: true,
                        },
                        wash,
                    );
                }
                let active = self.model.is_active(entity);
                if index > 0 && !prev_active && !active {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                width: bounds.width.min(1.0),
                                y: bounds.y + bounds.height * 0.16,
                                height: bounds.height * 0.68,
                                ..bounds
                            },
                            border: Border::default(),
                            shadow: Default::default(),
                            snap: true,
                        },
                        divider,
                    );
                }
                prev_active = active;
            }
            // The bar's outline, inside its edge, round the parts
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius: radius.into(),
                        width: OUTLINE,
                        color: theme.cosmic().bg_divider().into(),
                    },
                    shadow: Default::default(),
                    snap: true,
                },
                Color::TRANSPARENT,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let (base, help) = tree.children.split_at_mut(2);
        let mut tips: Vec<_> = self
            .tips
            .iter_mut()
            .zip(&mut base[1].children)
            .zip(layout.children().skip(1))
            .filter_map(|((tip, tree), region)| {
                tip.as_widget_mut()
                    .overlay(tree, region, renderer, viewport, translation)
            })
            .collect();
        // This help source shares the bar's native focus ID and bounds.
        // Only segment tips receive pointer events.
        tips.extend(self.keyboard_help.as_widget_mut().overlay(
            &mut help[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        ));
        (!tips.is_empty()).then(|| overlay::Group::with_children(tips).overlay())
    }
}

#[cfg(test)]
#[path = "segmented_control_tests.rs"]
mod tests;
