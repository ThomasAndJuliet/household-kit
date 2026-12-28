// SPDX-License-Identifier: GPL-3.0-only

//! Native section tabs as one queryable child of a recursive layout.
//!
//! A tab's label is in the `InterfaceEmphasised` style, current or not
//! (the library's fixed-section navigation: every label semibold), and its
//! icon is letter-sized beside it; a caller gives neither a size nor a
//! font. The narrowest form, libcosmic's own dropdown, is given the
//! `Interface` style's size, line and font.
//!
//! Two things here do not follow the module, and are in its list
//! (`text_style.rs`). The buttons are 44 high, or as high as their caller
//! says, at every interface size.
//!
//! **And tabs on screen do not survive a change of the interface size.**
//! The toolkit's segmented button keeps the paragraph of each label in its
//! state, under the label and its font and not under its size. So after a
//! change the labels already shaped stay at the old size, and the tabs are
//! as wide as those labels. What this module works out for itself, it
//! measures afresh, at the new size ([`Model::ranges`]): which tab the
//! pointer is on, and with it the name a compact tab shows, and how far a
//! scrolling bar goes to show the current tab. Those places are then not
//! where the tabs are drawn, so the name can be a neighbour's and the
//! current tab can be left partly out of view. It does not mend itself
//! while the tabs stay on screen. **An application therefore offers no
//! change of the interface size while it shows `Tabs`.** Their one caller
//! known is Specula, the section tabs of its header. The segmented control
//! has the same fault under it and works round it (`segmented_control.rs`,
//! `settle`); that is not repeated here, since these tabs are to be the
//! kit's own on iced, and shape their labels themselves.

use crate::forward::InChild;
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::widget::segmented_button::{Entity, SingleSelectModel};
use cosmic::{Element, Renderer, Theme, widget};

use crate::layout::{Child, Level, child, measure_element};
use crate::scroll::{SCROLLBAR_GAP, SCROLLBAR_WIDTH};
use crate::spacing::Kind;
use crate::text_style::{InterfaceSize, TextStyle, interface_size};
use std::cell::OnceCell;

/// A tab's label, current or not
const LABEL: TextStyle = TextStyle::InterfaceEmphasised;

/// The space between a tab's icon and its text: the [`Tab`](Kind::Tab)
/// kind's gap, in the whole pixels libcosmic's tab bar takes
fn icon_text_gap() -> u16 {
    Kind::Tab.gap().round() as u16
}

#[derive(Clone)]
pub struct Tab {
    pub label: String,
    pub icon: widget::icon::Handle,
}

/// Puts `tab` last in `model`, in the form its bar shows it, and as the
/// current tab if it is `current`. The full bar shows a tab's label. The
/// compact bar shows its icon, letter-sized beside a label as text is set
/// now, and the label of the current tab alone. Both the bars that are drawn
/// and the bars that are measured to find where each tab is
/// ([`Model::ranges`]) are made by this, so the two have one form.
fn insert(model: &mut SingleSelectModel, tab: &Tab, compact: bool, current: bool) -> Entity {
    let id = model.insert().id();
    if !compact || current {
        model.text_set(id, tab.label.clone());
    }
    if compact {
        let icon = widget::icon::icon(tab.icon.clone()).size(LABEL.letter_sized());
        model.icon_set(id, icon);
    }
    if current {
        model.activate(id);
    }
    id
}

/// The native model of the compact bar
struct Compact {
    model: SingleSelectModel,
    ids: Vec<Entity>,
}

impl Compact {
    /// The compact bar of `items` with `selected` current
    fn of(items: &[Tab], selected: usize) -> Self {
        let mut model = SingleSelectModel::default();
        // Insertion order gives each tab the same native entity in every
        // model made of the same items
        let ids = (items.iter().enumerate())
            .map(|(index, item)| insert(&mut model, item, true, index == selected))
            .collect();
        Self { model, ids }
    }
}

/// The compact bar at each interface size, made when it is first shown at
/// that size. One field for a size, so that every size there is has its own
/// and none is looked up by a number.
#[derive(Default)]
struct CompactBars {
    fourteen: OnceCell<Compact>,
    sixteen: OnceCell<Compact>,
    eighteen: OnceCell<Compact>,
}

impl CompactBars {
    fn at(&self, size: InterfaceSize) -> &OnceCell<Compact> {
        match size {
            InterfaceSize::Fourteen => &self.fourteen,
            InterfaceSize::Sixteen => &self.sixteen,
            InterfaceSize::Eighteen => &self.eighteen,
        }
    }
}

/// Persistent native models. Selection is a derived cache: call [`Model::select`]
/// whenever the application's canonical selected section changes.
///
/// The toolkit draws a tab's icon at the size its model holds, and a view
/// has the model by a shared reference, so a model made once would keep
/// its icons at the size of that moment. The compact bar's model is
/// therefore made when it is first shown at an interface size and kept
/// for that size: an icon's size is the one thing of what text is set in
/// that a model holds, and it follows the interface size alone. Choosing a
/// tab lets them all go.
pub struct Model {
    items: Vec<Tab>,
    names: Vec<String>,
    full: SingleSelectModel,
    full_ids: Vec<Entity>,
    compact: CompactBars,
    selected: usize,
    button_height: u16,
    id: widget::segmented_button::Id,
}

impl Model {
    pub fn new(items: Vec<Tab>, selected: usize) -> Self {
        assert!(!items.is_empty(), "a tab strip has at least one section");
        let mut full = SingleSelectModel::default();
        let mut full_ids = Vec::with_capacity(items.len());
        for item in &items {
            full_ids.push(insert(&mut full, item, false, false));
        }
        let names = items.iter().map(|item| item.label.clone()).collect();
        let mut model = Self {
            items,
            names,
            full,
            full_ids,
            compact: CompactBars::default(),
            selected: 0,
            button_height: 44,
            id: widget::segmented_button::Id::unique(),
        };
        model.select(selected);
        model
    }

    #[cfg_attr(
        not(test),
        expect(
            clippy::indexing_slicing,
            reason = "the tab strip's rebuild as the kit's own"
        )
    )]
    pub fn select(&mut self, selected: usize) {
        assert!(selected < self.items.len());
        self.selected = selected;
        self.full.activate(self.full_ids[selected]);
        // The compact bars name the tab that was current: made again when
        // next shown
        self.compact = CompactBars::default();
    }

    /// The compact bar's model at the interface size in force
    fn compact(&self) -> &Compact {
        self.compact
            .at(interface_size())
            .get_or_init(|| Compact::of(&self.items, self.selected))
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn button_height(mut self, height: u16) -> Self {
        self.button_height = height;
        self
    }

    /// Where each tab starts and ends along the bar, from the width of a
    /// bar of that tab alone, measured as text is set now. That is where the
    /// tabs are drawn, except after a change of the interface size (the
    /// module's description).
    fn ranges(&self, compact: bool, renderer: &Renderer) -> Vec<(f32, f32)> {
        let mut start = 0.0;
        let mut ranges = Vec::with_capacity(self.items.len());
        for (index, item) in self.items.iter().enumerate() {
            let mut single = SingleSelectModel::default();
            let id = insert(&mut single, item, compact, index == self.selected);
            let width = measure_element(
                || {
                    native_bar(
                        &single,
                        vec![id],
                        |_| (),
                        self.button_height,
                        widget::segmented_button::Id::unique(),
                    )
                },
                renderer,
            )
            .width;
            ranges.push((start, start + width));
            start += width;
        }
        ranges
    }

    #[cfg_attr(
        not(test),
        expect(
            clippy::indexing_slicing,
            reason = "the tab strip's rebuild as the kit's own"
        )
    )]
    fn selected_range(&self, renderer: &Renderer) -> (f32, f32) {
        self.ranges(false, renderer)[self.selected]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overflow {
    /// Labels at 0/1, active label and icons at 2, named dropdown at 3.
    Dropdown,
    /// Full labels at 0; a horizontally scrolling viewport at 1/2/3.
    /// Reserves 10px below the button height for the scrollbar and gap.
    Scroll { minimum_viewport: f32 },
}

/// Native tab hover/selection styling, with the terminal's plain inactive
/// title colour on hover and press.
pub fn style() -> cosmic::theme::SegmentedButton {
    cosmic::theme::SegmentedButton::Custom(Box::new(|theme| {
        use widget::segmented_button::StyleSheet;
        let mut appearance = theme.horizontal(&cosmic::theme::SegmentedButton::TabBar);
        appearance.hover.text_color = appearance.inactive.text_color;
        appearance.pressed.text_color = appearance.inactive.text_color;
        appearance
    }))
}

#[cfg_attr(
    not(test),
    expect(
        clippy::expect_used,
        reason = "the tab strip's rebuild as the kit's own"
    )
)]
fn native_bar<'a, Message: Clone + 'static>(
    model: &'a SingleSelectModel,
    ids: Vec<Entity>,
    on_select: fn(usize) -> Message,
    button_height: u16,
    id: widget::segmented_button::Id,
) -> Element<'a, Message> {
    widget::tab_bar::horizontal(model)
        .id(id)
        .minimum_button_width(0)
        .maximum_button_width(u16::MAX)
        .button_height(button_height)
        .font_active(LABEL.font())
        .font_hovered(LABEL.font())
        .font_inactive(LABEL.font())
        .font_size(LABEL.size())
        .line_height(LABEL.line_height())
        .button_spacing(icon_text_gap())
        .spacing(0)
        .width(Length::Shrink)
        .style(style())
        .on_activate(move |entity| {
            on_select(
                ids.iter()
                    .position(|id| *id == entity)
                    .expect("native tab belongs to model"),
            )
        })
        .into()
}

/// A tab strip reports its own measurements; the enclosing parent chooses the
/// level and allocated box. It never restarts level selection internally.
pub fn strip<'a, Message: Clone + 'static>(
    model: &'a Model,
    overflow: Overflow,
    on_select: fn(usize) -> Message,
) -> Child<'a, Message> {
    if let Overflow::Scroll { minimum_viewport } = overflow {
        assert!(minimum_viewport.is_finite() && minimum_viewport >= 0.0);
    }
    child(move |level| match (overflow, level) {
        (Overflow::Dropdown, Level::AllPermitted) => widget::container(
            widget::dropdown(&model.names, Some(model.selected), on_select)
                .text_size(TextStyle::Interface.size())
                .text_line_height(TextStyle::Interface.line_height())
                .font(TextStyle::Interface.font()),
        )
        .height(Length::Fixed(f32::from(model.button_height)))
        .into(),
        (Overflow::Dropdown, Level::Strong) => Element::new(NamedTabs {
            model,
            on_select,
            compact: true,
            content: widget::space().into(),
        }),
        (Overflow::Scroll { .. }, _) => {
            let content = cosmic::iced::widget::scrollable(native_bar(
                &model.full,
                model.full_ids.clone(),
                on_select,
                model.button_height,
                model.id.clone(),
            ))
            .direction(cosmic::iced::widget::scrollable::Direction::Horizontal(
                cosmic::iced::widget::scrollable::Scrollbar::new()
                    .width(SCROLLBAR_WIDTH)
                    .scroller_width(SCROLLBAR_WIDTH)
                    .spacing(SCROLLBAR_GAP),
            ))
            .width(Length::Fill)
            .height(Length::Fixed(
                f32::from(model.button_height) + SCROLLBAR_WIDTH + SCROLLBAR_GAP,
            ))
            .into();
            Element::new(Reveal { model, content })
        }
        _ => Element::new(NamedTabs {
            model,
            on_select,
            compact: false,
            content: widget::space().into(),
        }),
    })
    .minimum_width(move |level, preferred| match overflow {
        Overflow::Scroll { minimum_viewport } if level >= Level::Mild => {
            minimum_viewport.min(preferred.width)
        }
        _ => preferred.width,
    })
}

#[derive(Default)]
struct HoverState {
    hovered: Option<usize>,
    ranges: Vec<(f32, f32)>,
}

struct NamedTabs<'a, Message> {
    model: &'a Model,
    on_select: fn(usize) -> Message,
    compact: bool,
    content: Element<'a, Message>,
}

#[cfg_attr(
    not(test),
    expect(
        clippy::indexing_slicing,
        reason = "the tab strip's rebuild as the kit's own"
    )
)]
fn compact_with_tip<'a, Message: Clone + 'static>(
    model: &'a Model,
    hovered: Option<usize>,
    on_select: fn(usize) -> Message,
    compact: bool,
) -> Element<'a, Message> {
    let label = hovered
        .map(|index| model.items[index].label.clone())
        .unwrap_or_default();
    crate::native_tooltip(
        native_bar(
            if compact {
                &model.compact().model
            } else {
                &model.full
            },
            if compact {
                model.compact().ids.clone()
            } else {
                model.full_ids.clone()
            },
            on_select,
            model.button_height,
            model.id.clone(),
        ),
        crate::tooltip::tip_words(label),
        widget::tooltip::Position::FollowCursor,
        !compact || hovered.is_none() || hovered == Some(model.selected),
    )
}

impl<Message: Clone + 'static> Widget<Message, Theme, Renderer> for NamedTabs<'_, Message> {
    forward_widget!(Message, Theme, Renderer; draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<HoverState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(HoverState::default())
    }
    fn diff(&mut self, _: &mut Tree) {}
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<HoverState>();
        state.ranges = self.model.ranges(self.compact, renderer);
        self.content = compact_with_tip(self.model, state.hovered, self.on_select, self.compact);
        tree.diff_children(std::slice::from_mut(&mut self.content));
        self.content
            .as_widget_mut()
            .layout_in(&mut tree.children, renderer, limits)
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
        let state = tree.state.downcast_mut::<HoverState>();
        let hovered = cursor.position_over(layout.bounds()).and_then(|point| {
            state.ranges.iter().position(|(start, end)| {
                point.x - layout.bounds().x >= *start && point.x - layout.bounds().x < *end
            })
        });
        if state.hovered != hovered {
            state.hovered = hovered;
            self.content = compact_with_tip(self.model, hovered, self.on_select, self.compact);
            tree.diff_children(std::slice::from_mut(&mut self.content));
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
        self.content.as_widget_mut().update_in(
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
}

#[derive(Default)]
struct RevealState {
    last: Option<(usize, u32, u32, u32)>,
}

struct Reveal<'a, Message> {
    model: &'a Model,
    content: Element<'a, Message>,
}

impl<Message> Widget<Message, Theme, Renderer> for Reveal<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, draw, update, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<RevealState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(RevealState::default())
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self
            .content
            .as_widget_mut()
            .layout_in(&mut tree.children, renderer, limits);
        let (start, end) = self.model.selected_range(renderer);
        let key = (
            self.model.selected,
            node.size().width.to_bits(),
            start.to_bits(),
            end.to_bits(),
        );
        let state = tree.state.downcast_mut::<RevealState>();
        if state.last != Some(key) {
            state.last = Some(key);
            self.content.as_widget_mut().operate_in(
                &mut tree.children,
                Layout::new(&node),
                renderer,
                &mut RevealSelection { start, end },
            );
        }
        node
    }
}

struct RevealSelection {
    start: f32,
    end: f32,
}
impl Operation for RevealSelection {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn scrollable(
        &mut self,
        _id: Option<&cosmic::iced::advanced::widget::Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        let offset = if self.start < translation.x {
            self.start
        } else if self.end > translation.x + bounds.width {
            (self.end - bounds.width).min(self.start)
        } else {
            translation.x
        };
        state.scroll_to(
            cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset {
                x: Some(offset.clamp(0.0, (content.width - bounds.width).max(0.0))),
                y: None,
            },
        );
    }
}

#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
