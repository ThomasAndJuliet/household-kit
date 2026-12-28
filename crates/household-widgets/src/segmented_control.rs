// SPDX-License-Identifier: GPL-3.0-only

//! Native conjoined choices for forms.
//!
//! The bar is a toggle, so it is a toggle high ([`toggle_height`]: 26 at
//! the default interface size), not a button's height. Its [`OUTLINE`] is
//! drawn by the bar inside its own edge
//! and takes no layout room (household padding system: "the iced approach
//! of considering the border as drawn inside the box"): the native parts are
//! laid out one outline's width inside the bar, so a chosen end part's fill
//! meets the outline and the outline never covers a part's fill or its
//! keyboard focus, which libcosmic draws on the part's own edge. The chosen
//! part is the muted accent with its label emphasised, and every part is
//! measured in both styles, so choosing one moves nothing.
//!
//! Its words are in the styles of the type module ([`LABEL`], [`CHOSEN`]),
//! which the toolkit's segmented button is told as a size, a line and a
//! font for each state, since it shapes and keeps the paragraphs of its
//! labels itself. What it keeps is made anew when what text is set in
//! changes ([`in_force`]).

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
use crate::spacing::{SPACE_S, SPACE_XXS, toggle_height};
use crate::text_style::{TextStyle, in_force};
use crate::window::Owner;
use crate::{TIP_WIDTH, Tip, muted_colours, tooltip_with};

/// A part's label
const LABEL: TextStyle = TextStyle::Interface;
/// The chosen part's label
const CHOSEN: TextStyle = TextStyle::InterfaceEmphasised;
/// The stroke round the bar, inside its edge: a line, not a layout size
pub const OUTLINE: f32 = 1.0;

/// A font no part of a bar is drawn in: the label's, in the slant the
/// label's is not. The two styles a bar is drawn in differ in weight and
/// have one slant, so the other slant is neither of them.
fn undrawn_font() -> cosmic::font::Font {
    use cosmic::iced::font::Style;
    let label = LABEL.font();
    cosmic::font::Font {
        style: match label.style {
            Style::Normal => Style::Italic,
            Style::Italic | Style::Oblique => Style::Normal,
        },
        ..label
    }
}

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
) -> Element<'a, M> {
    if choices.is_empty() {
        return widget::Space::new().width(0).height(toggle_height()).into();
    }

    Element::new(Control::new(choices, selected, part_width, reserve_icon))
}

/// The room a label takes whether its part is chosen or not
fn label_width(text: &str) -> f32 {
    LABEL.width_of(text).max(CHOSEN.width_of(text))
}

/// Width for a full label in either style, including the theme's insets
/// and, when reserved, the icon and gap: a whole number of pixels, rounded
/// up, so that a part given exactly this loses nothing of its label to a
/// fraction when its insets are taken off again.
pub fn preferred_part_width(label: &str, has_icon_slot: bool) -> f32 {
    let icon_slot = if has_icon_slot {
        f32::from(LABEL.letter_sized()) + SPACE_XXS
    } else {
        0.0
    };
    (2.0 * SPACE_S + icon_slot + label_width(label)).ceil()
}

/// What a part's tip says: a tip's words, no wider than a tip is
fn tip_content<M: 'static>(text: String) -> Element<'static, M> {
    widget::container(crate::tooltip::tip_words(text))
        .max_width(TIP_WIDTH)
        .into()
}

fn tip_target<M: 'static>(text: Option<String>) -> Element<'static, M> {
    let space = widget::Space::new()
        .width(Length::Fill)
        .height(Length::Fill);
    match text {
        Some(text) => tooltip_with(
            space,
            Tip::new(text.clone(), move || tip_content(text.clone())),
            widget::tooltip::Position::Bottom,
        ),
        None => space.into(),
    }
}

fn keyboard_help<M: 'static>(id: Id, text: String) -> Element<'static, M> {
    let content = household_layout::child(move |_| tip_content(text.clone()))
        .minimum_width(|_, preferred| preferred.width.min(TEXT_MIN_WIDTH));
    hover_box_owned(
        Owner::WindowIfAny,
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
    /// The size the icons have now, which the toolkit draws them at. It is
    /// the bar's own and not the tree's, since a bar can be built when text
    /// is set in one size and first given a tree when it is set in another.
    icon_size: u16,
    tips: Vec<Element<'static, M>>,
    disabled_reasons: String,
    keyboard_help: Element<'static, M>,
    /// The labels, of which the widest sets what a part prefers
    labels: Vec<String>,
    /// The width of a part its caller gave, for bars that are to match
    given_part_width: Option<f32>,
    has_icon_slot: bool,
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
    ) -> Self {
        let part_width = part_width.filter(|width| width.is_finite() && *width >= 0.0);
        // The toolkit's segmented button takes its parts' padding and the
        // gap between an icon and its text in whole pixels
        let inset = SPACE_S as u16;
        let gap = SPACE_XXS as u16;
        let has_icon_slot = reserve_icon || choices.iter().any(|choice| choice.icon.is_some());
        let labels = choices.iter().map(|choice| choice.label.clone()).collect();
        let empty_icon =
            reserve_icon.then(|| icon::icon(icon::from_raster_pixels(1, 1, &[0, 0, 0, 0][..])));
        let icon_size = LABEL.letter_sized();
        let mut model = SingleSelectModel::default();
        let mut tips = Vec::with_capacity(choices.len());
        let mut icons = Vec::new();
        let mut disabled_reasons = Vec::new();
        let mut can_activate = false;
        for (index, choice) in choices.into_iter().enumerate() {
            let icon = choice.icon.or_else(|| empty_icon.clone());
            let enabled = choice.message.is_some();
            if !enabled && let Some(reason) = &choice.tip {
                disabled_reasons.push(format!("{}\n{reason}", choice.label));
            }
            // Insertion order gives each index the same native entity on rebuild.
            let id = model.insert().text(choice.label).id();
            if let Some(icon) = icon {
                let icon = icon.size(icon_size);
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
            tips.push(tip_target(choice.tip));
        }
        Self {
            model,
            icons,
            icon_size,
            tips,
            disabled_reasons: disabled_reasons.join("\n\n"),
            keyboard_help: widget::Space::new().into(),
            labels,
            given_part_width: part_width,
            has_icon_slot,
            inset,
            gap,
            can_activate,
            icons_fit: true,
        }
    }

    /// Gives the icons the size that is letter-sized beside a label as text
    /// is set now, if the bar was built, or last sized them, when that was
    /// another.
    fn size_icons(&mut self) {
        let size = LABEL.letter_sized();
        if self.icon_size == size {
            return;
        }
        self.icon_size = size;
        for (entity, icon) in &mut self.icons {
            *icon = icon.clone().size(size);
            if self.icons_fit {
                self.model.icon_set(*entity, icon.clone());
            }
        }
    }

    /// What a part needs to show the widest label whole, as text is set
    /// now. Adding the icon slots must leave every label readable in full,
    /// so the icons are shown only in a part at least this wide.
    fn widest_part(&self) -> f32 {
        self.labels
            .iter()
            .map(|label| preferred_part_width(label, self.has_icon_slot))
            .fold(0.0, f32::max)
    }

    /// Brings the bar to how text is set now: its icons, whose size the bar
    /// knows, and the labels the toolkit has shaped, which are in `tree`
    /// with the number of what text was set in when they were shaped. This
    /// is asked when the bar is shown to the tree and again when it is laid
    /// out, since a bar that is kept (by the toolkit's `lazy`) is laid out
    /// without being shown to the tree. So nothing of type that a bar is
    /// built with outlasts a change, but one number that is not its own: a
    /// `part_width` its caller gave is the caller's, and stays what it was
    /// until the caller gives another. A caller that measured it
    /// ([`preferred_part_width`]) measures it again.
    fn settle(&mut self, tree: &mut Tree) {
        self.size_icons();
        let now = in_force();
        let set_in = tree.state.downcast_mut::<u64>();
        if *set_in == now {
            return;
        }
        *set_in = now;
        // The toolkit keeps a paragraph of each label in its state and
        // shapes it again only when the label or its font is another: not
        // when the size or the line is, which is what changes with the
        // interface size. Its state also holds the keyboard focus and the
        // part that has it, and gives no way to remake the paragraphs
        // alone. So the bar is first shown to that state in a font it is
        // not drawn in, and then (by the caller) as it is: each label's
        // font is another both times, and each paragraph is shaped twice,
        // the second time as it is drawn now. Nothing else of the state is
        // touched, so the focus stays where it was.
        //
        // This works round the toolkit and leans on what it keeps its
        // paragraphs under. It lasts, with `undrawn_font`, until this
        // control is the kit's own on iced and shapes its labels itself;
        // nothing is to be changed in the toolkit for it, and nothing else
        // is to be built on it. Should a move of the libcosmic pin bring a
        // toolkit that shapes them again,
        // `the_toolkit_keeps_a_labels_paragraph_through_a_change_of_size`
        // fails, and the work-round can go sooner.
        let Some(native_tree) = tree.children.first_mut() else {
            return;
        };
        let other = undrawn_font();
        self.native(Some(native_tree), f32::INFINITY)
            .font_active(other)
            .font_hovered(other)
            .font_inactive(other)
            .diff(native_tree);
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
            .button_height((toggle_height() - 2.0 * OUTLINE) as u16)
            .minimum_button_width(0)
            .button_alignment(Alignment::Start)
            .button_padding([inset, 0, inset, 0])
            .button_spacing(self.gap)
            .font_active(CHOSEN.font())
            .font_hovered(LABEL.font())
            .font_inactive(LABEL.font())
            .font_size(LABEL.size())
            .line_height(LABEL.line_height())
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
        let fits = segment_width >= self.widest_part();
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

#[cfg_attr(
    not(test),
    expect(
        clippy::indexing_slicing,
        reason = "the segmented control as the kit's own"
    )
)]
impl<M: Clone + 'static> Widget<M, Theme, Renderer> for Control<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Self>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(in_force())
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
        self.settle(tree);
        let native_tree = &mut tree.children[0];
        self.native(Some(native_tree), f32::INFINITY)
            .diff(native_tree);
        tree.children[1].diff_children(&mut self.tips);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fixed(toggle_height()))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.settle(tree);
        let count = self.model.len() as f32;
        let part_width = self.given_part_width.unwrap_or_else(|| self.widest_part());
        // What the bar prefers is its parts and the outline at both ends:
        // the parts stand inside the outline, so a bar that preferred the
        // parts alone would give each a little less than its label needs
        let preferred = Size::new(
            (part_width * count + 2.0 * OUTLINE).min(f32::MAX),
            toggle_height(),
        );
        let size = limits.resolve(Length::Shrink, self.size().height, preferred);
        let inner = Size::new(
            (size.width - 2.0 * OUTLINE).max(0.0),
            (size.height - 2.0 * OUTLINE).max(0.0),
        );
        self.fit_icons(inner.width / count);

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
            self.keyboard_help = keyboard_help(id, self.disabled_reasons.clone());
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
