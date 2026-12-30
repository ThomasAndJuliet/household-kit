// SPDX-License-Identifier: GPL-3.0-only

//! The user-content tab strip: tabs the user opens, closes and reorders,
//! as against the fixed sections of [`tabs`](crate::tabs). The rules
//! (15 November):
//!
//! - a title has at least seven characters' worth of the UI font's space
//!   ([`MINIMUM_TITLE_CHARS`]), excluding icon, close control and padding;
//! - the sequence is stable: selection and overflow never reorder tabs, and
//!   pressing a visible tab leaves the strip where it is;
//! - when the tabs do not all fit, a LEFT and a RIGHT overflow button each
//!   open a menu of the tabs hidden on that side, nearest first (the left
//!   menu is the strip in reverse). The menus are the window's own: the
//!   buttons are [`trigger`](crate::window::trigger)s of roots the app
//!   provides panels for, built with [`TabStripModel::overflow_menu`];
//! - choosing a hidden tab recentres on it as far as the ends permit;
//!   resizing and keyboard stepping move only enough to keep the selection
//!   visible; closing leaves the strip where it is, the gap filled from the
//!   end;
//! - a tab's one information card shows at the normal delay, anchored to the
//!   tab: the action explanation, then the preview.
//!
//! Tabs have COSMIC's tab bar's measures (libcosmic's `tab_bar`, as
//! Terminal sets it up): they share the strip's width equally, each as wide
//! as the strip is divided by the tabs, never narrower than the seven
//! characters and the tab's other contents need ([`MINIMUM_TITLE_CHARS`]),
//! with `SPACE_S` (16) before the icon and after the title (eight
//! after a close control) and `SPACE_XXS` (8) between parts. COSMIC's tab bar has no maximum
//! width: the 250 pixels it is built with is only the measure of a tab
//! given its natural width, which a bar filling its width never uses.
//!
//! The title is a box the app supplies ([`Tab::title`], a layout
//! [`Child`]); the strip only gives it room, and the box reports any
//! truncation. The mouse wheel over an overflowing strip scrolls it
//! sideways without selecting.
//!
//! **The keyboard.** The tabs are one stop: Tab comes to the current tab, or to
//! the one that has the focus, and goes on past the others. Left, Right, Home and
//! End move the focus among all the tabs, and Enter or Space goes to the one that
//! has it. A tab that gets the focus is brought into view. The wheel may take it
//! out of view again, and it is the one stop as before. A menu only borrows the
//! focus, so the strip stays where it is as one opens and as it closes. A tab's
//! close button is no stop: a tab is closed by keyboard from its menu, which is
//! the application's ([`TabStrip::decorate`]). F6 goes to the content the tabs are
//! for and back ([`TabStrip::editor`]).
//!
//! A tab is a button of the kit's (`pressable.rs`) which acts as the mouse
//! goes down on it, so a tab is gone to at once and can be dragged from there.
//! A finger goes to it as it is lifted.
//! Dragging reorders it among the visible tabs; dragging beyond them is not
//! designed yet and does nothing. Which tab is held is that tab's own to say.
//! The strip asks it, and itself knows only where the drag began. What an
//! application puts round a tab asks it in the same way ([`is_held`]).

use crate::button::Button;
use crate::forward::InChild;
use crate::layout::{self as engine, AnchorCandidate, Child, Level};
use crate::list_navigation::Axis;
use crate::menu::{Menu, MenuItem};
use crate::popup::{self, FocusProbe};
use crate::pressable::{self, Ink, Paint, Pressable, Said, Standing, State as PressState};
use crate::spacing::Kind;
use crate::text_style::TextStyle;
use crate::tooltip::Tip;
use crate::window::{Toggle, hover_box, trigger};
use cosmic::iced::advanced::renderer::Renderer as _;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Color, Event, Length, Padding, Point, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme, widget};
use std::cell::Cell;
use std::rc::Rc;

/// The style a tab's title is in: the design draws one tab, a control high,
/// with its title in `Interface`. The title is a box the app supplies, and
/// this is the style it is to be in: the strip measures a title's least
/// room in it, and a tab's icon and the close control's are letter-sized
/// beside it.
pub const TITLE: TextStyle = TextStyle::Interface;
/// The least a title is given, in characters' worth of the UI font
pub const MINIMUM_TITLE_CHARS: f32 = 7.0;
/// Pointer travel before a press on a tab is a drag: the 25 pixels Terminal
/// gave libcosmic's tab bar
const DRAG_THRESHOLD: f32 = 25.0;
/// The selected tab's line, and the thin line under the others, as COSMIC's
/// tab bar draws them (its `active_width` of 4 and 1)
const UNDERLINE: f32 = 4.0;
const THIN_LINE: f32 = 1.0;
/// How far one notch of a wheel scrolls the strip
const WHEEL_LINE: f32 = 48.0;

/// A tab's identity, the app's and stable across reordering
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TabId(pub u64);

/// Which end of the strip an overflow menu is for
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Overflow {
    Left,
    Right,
}

// --- Geometry: the rules, as pure functions ---------------------------------

/// Pure strip geometry, in pixels along the strip. `total` is the tabs'
/// whole width, `viewport` the width they show through.
// It passes, and `tab_strip`'s exception would cover it too
#[cfg_attr(not(test), deny(clippy::indexing_slicing))]
pub mod geometry {
    /// The furthest the strip scrolls
    pub fn max_offset(total: f32, viewport: f32) -> f32 {
        (total - viewport).max(0.0)
    }

    /// `offset` brought within the ends: this is what fills a gap left by a
    /// closed tab or a wider window, without recentring on anything
    pub fn clamp(offset: f32, total: f32, viewport: f32) -> f32 {
        offset.clamp(0.0, max_offset(total, viewport))
    }

    /// The offset that centres the tab `start..end`, as far as the ends permit
    pub fn centre(start: f32, end: f32, total: f32, viewport: f32) -> f32 {
        clamp((start + end) / 2.0 - viewport / 2.0, total, viewport)
    }

    /// The least movement from `offset` that shows the tab `start..end` in
    /// full (its start, if it is wider than the viewport)
    pub fn reveal(offset: f32, start: f32, end: f32, total: f32, viewport: f32) -> f32 {
        let moved = if start < offset || end - start > viewport {
            start
        } else if end > offset + viewport {
            end - viewport
        } else {
            offset
        };
        clamp(moved, total, viewport)
    }

    /// How many leading tabs lie wholly out of view, and the index of the
    /// first trailing tab wholly out of view (the count when none is). A
    /// tab partly in view is visible: it can be pressed.
    pub fn hidden(starts_and_widths: &[(f32, f32)], offset: f32, viewport: f32) -> (usize, usize) {
        const EPS: f32 = 0.5;
        let left = starts_and_widths
            .iter()
            .take_while(|(start, width)| start + width <= offset + EPS)
            .count();
        let right = starts_and_widths
            .iter()
            .position(|(start, _)| *start >= offset + viewport - EPS)
            .map_or(starts_and_widths.len(), |at| at.max(left));
        (left, right)
    }
}

// --- The model --------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    Centre,
    Reveal,
}

#[derive(Clone, Copy, Debug)]
struct Request {
    seq: u64,
    wanted: Wanted,
    tab: TabId,
}

/// The tabs' order and selection, which the app owns. The scroll position
/// belongs to the strip widget; the model asks it to centre on or reveal a
/// tab, and keeps what the strip last showed so that the overflow menus list
/// what is hidden.
#[derive(Clone)]
pub struct TabStripModel {
    order: Vec<TabId>,
    selected: Option<TabId>,
    request: Option<Request>,
    seq: u64,
    shown: Rc<Cell<(usize, usize)>>,
}

impl Default for TabStripModel {
    fn default() -> Self {
        Self::new(Vec::new(), None)
    }
}

impl TabStripModel {
    pub fn new(order: Vec<TabId>, selected: Option<TabId>) -> Self {
        let selected = selected.filter(|id| order.contains(id));
        let count = order.len();
        let mut model = Self {
            order,
            selected,
            request: None,
            seq: 0,
            shown: Rc::new(Cell::new((0, count))),
        };
        if let Some(tab) = model.selected {
            model.ask(Wanted::Reveal, tab);
        }
        model
    }

    pub fn order(&self) -> &[TabId] {
        &self.order
    }

    pub fn selected(&self) -> Option<TabId> {
        self.selected
    }

    fn ask(&mut self, wanted: Wanted, tab: TabId) {
        self.seq += 1;
        self.request = Some(Request {
            seq: self.seq,
            wanted,
            tab,
        });
    }

    /// A press on a visible tab: selects it and leaves the strip where it is
    pub fn select_visible(&mut self, tab: TabId) {
        if self.order.contains(&tab) {
            self.selected = Some(tab);
        }
    }

    /// A tab chosen from an overflow menu: selected, and the strip recentres
    /// on it as far as its ends permit
    pub fn choose_hidden(&mut self, tab: TabId) {
        if self.order.contains(&tab) {
            self.selected = Some(tab);
            self.ask(Wanted::Centre, tab);
        }
    }

    /// Keyboard stepping to the neighbour `delta` places away (no wrap):
    /// the strip moves only enough to show it in full
    pub fn step(&mut self, delta: isize) -> Option<TabId> {
        let at = self
            .order
            .iter()
            .position(|id| Some(*id) == self.selected)?;
        let to = at
            .checked_add_signed(delta)?
            .min(self.order.len().saturating_sub(1));
        let tab = self.order[to];
        self.selected = Some(tab);
        self.ask(Wanted::Reveal, tab);
        Some(tab)
    }

    /// Take the order and selection an app keeps itself (its own tab model),
    /// for one that changes them where the strip cannot see. A selection
    /// that moved is shown in full, as keyboard stepping shows it; one the
    /// strip itself made ([`Self::select_visible`], [`Self::choose_hidden`])
    /// has already moved nothing and asks nothing more. The strip is
    /// not otherwise moved: a closed tab's gap is filled from the end.
    pub fn sync(&mut self, order: Vec<TabId>, selected: Option<TabId>) {
        self.order = order;
        let selected = selected.filter(|id| self.order.contains(id));
        if selected != self.selected {
            self.selected = selected;
            if let Some(tab) = selected {
                self.ask(Wanted::Reveal, tab);
            }
        }
    }

    /// Add a tab at `index` (the end if beyond it). A selected new tab is
    /// shown in full.
    pub fn insert(&mut self, index: usize, tab: TabId, select: bool) {
        if self.order.contains(&tab) {
            return;
        }
        self.order.insert(index.min(self.order.len()), tab);
        if select || self.selected.is_none() {
            self.selected = Some(tab);
            self.ask(Wanted::Reveal, tab);
        }
    }

    /// Close a tab. An unselected one leaves the selection alone; the
    /// selected one gives it to its right neighbour, else its left. The
    /// strip does not recentre: the gap is filled from the end. Returns the
    /// selection afterwards.
    pub fn close(&mut self, tab: TabId) -> Option<TabId> {
        let Some(at) = self.order.iter().position(|id| *id == tab) else {
            return self.selected;
        };
        self.order.remove(at);
        if self.selected == Some(tab) {
            self.selected = self
                .order
                .get(at)
                .or_else(|| at.checked_sub(1).and_then(|left| self.order.get(left)))
                .copied();
            if let Some(next) = self.selected {
                self.ask(Wanted::Reveal, next);
            }
        }
        self.selected
    }

    /// Move `tab` to `index` of the sequence (the sequence otherwise
    /// never changes). The selection stays on the same tab.
    pub fn reorder(&mut self, tab: TabId, index: usize) {
        if let Some(at) = self.order.iter().position(|id| *id == tab) {
            let tab = self.order.remove(at);
            self.order.insert(index.min(self.order.len()), tab);
        }
    }

    /// The tabs wholly out of view on `side`, nearest to the strip's view
    /// first: the left list is the strip in reverse
    pub fn hidden(&self, side: Overflow) -> Vec<TabId> {
        let (left, right) = self.shown.get();
        let (left, right) = (left.min(self.order.len()), right.min(self.order.len()));
        match side {
            Overflow::Left => self.order[..left].iter().rev().copied().collect(),
            Overflow::Right => self.order[right..].to_vec(),
        }
    }

    /// The menu of `side`'s hidden tabs, nearest first, in the window's
    /// shared menu form. `item` makes each row (its message should call
    /// [`Self::choose_hidden`]).
    pub fn overflow_menu<M>(&self, side: Overflow, item: impl Fn(TabId) -> MenuItem<M>) -> Menu<M> {
        self.hidden(side)
            .into_iter()
            .fold(Menu::new(), |menu, tab| menu.item(item(tab)))
    }
}

// --- The tab and the strip --------------------------------------------------

/// One tab as the app describes it
pub struct Tab<'a, M> {
    pub id: TabId,
    /// The title box, built for `emphasised` (selected or hovered), in
    /// the style [`TITLE`] and its emphasised fellow. The strip gives it room: at least seven characters.
    pub title: Rc<dyn Fn(bool) -> Child<'a, M> + 'a>,
    /// The tab's icon, as the app makes it (its colours its own). Its
    /// size is the strip's to say: the strip draws it letter-sized beside
    /// the title ([`TextStyle::letter_sized`] of [`TITLE`]), which is the
    /// room it counts for it, whatever size it was made at.
    pub icon: Option<widget::icon::Icon>,
    /// The selected underline's colour (the tab's identity), else the accent
    pub identity: Option<Color>,
    /// What pressing the tab does, for its information card
    pub action: String,
    /// The preview shown after the action explanation
    pub preview: Option<Child<'a, M>>,
    pub on_select: M,
    pub on_close: Option<M>,
}

type Decorate<'a, M> = Rc<dyn Fn(TabId, Element<'a, M>) -> Element<'a, M> + 'a>;
type CloseControl<'a, M> = Box<dyn Fn(TabId, M) -> Element<'a, M> + 'a>;

/// The strip. Build one each view.
pub struct TabStrip<'a, M, R> {
    namespace: String,
    model: TabStripModel,
    tabs: Vec<Tab<'a, M>>,
    roots: (R, R),
    on_reorder: Option<Rc<dyn Fn(TabId, usize) -> M + 'a>>,
    decorate: Option<Decorate<'a, M>>,
    close_control: Option<(f32, CloseControl<'a, M>)>,
    /// Set by the app; otherwise a control's height
    height: Option<f32>,
    editor: Option<Id>,
}

impl<'a, M: Clone + 'static, R: Clone + 'static> TabStrip<'a, M, R> {
    /// `tabs` in the model's order; `left` and `right` are the roots of the
    /// window's chain the overflow buttons open. Ids are made under
    /// `namespace`.
    pub fn new(
        namespace: impl Into<String>,
        model: &TabStripModel,
        tabs: Vec<Tab<'a, M>>,
        left: R,
        right: R,
    ) -> Self {
        debug_assert!(
            tabs.iter()
                .map(|tab| tab.id)
                .eq(model.order.iter().copied()),
            "the tabs are the model's, in its order"
        );
        Self {
            namespace: namespace.into(),
            model: model.clone(),
            tabs,
            roots: (left, right),
            on_reorder: None,
            decorate: None,
            close_control: None,
            height: None,
            editor: None,
        }
    }

    /// The id of a tab, its information card's anchor and its focus target. The
    /// tabs are one stop, so an application's operation that gives the focus by
    /// name finds the current tab, or the one that has it already
    pub fn tab_id(namespace: &str, tab: TabId) -> Id {
        Id::new(format!("{namespace}:tab:{}", tab.0))
    }

    /// The id of a tab's own close button
    fn close_id(namespace: &str, tab: TabId) -> Id {
        Id::new(format!("{namespace}:tab-close:{}", tab.0))
    }

    /// The id of an overflow button: its menu's root panel anchors at it
    pub fn overflow_id(namespace: &str, side: Overflow) -> Id {
        Id::new(format!("{namespace}:tab-overflow:{side:?}"))
    }

    /// What a drag of a tab onto another visible tab publishes: the tab and
    /// the index it takes in the sequence (then call [`TabStripModel::reorder`])
    pub fn on_reorder(mut self, on_reorder: impl Fn(TabId, usize) -> M + 'a) -> Self {
        self.on_reorder = Some(Rc::new(on_reorder));
        self
    }

    /// Wrap each tab (the app's context menu, detach gesture); the tab's own
    /// information and selection stay inside it. The tab takes the presses on
    /// it, so a wrapper that begins a gesture from one asks [`is_held`]
    pub fn decorate(
        mut self,
        decorate: impl Fn(TabId, Element<'a, M>) -> Element<'a, M> + 'a,
    ) -> Self {
        self.decorate = Some(Rc::new(decorate));
        self
    }

    /// Supply a close control with a known width for tabs that have a close
    /// action. The caller can attach its localised tooltip and control ID.
    /// The strip reserves that width even at the minimum tab size.
    pub fn close_control(
        mut self,
        width: f32,
        control: impl Fn(TabId, M) -> Element<'a, M> + 'a,
    ) -> Self {
        assert!(width.is_finite() && width > 0.0);
        self.close_control = Some((width, Box::new(control)));
        self
    }

    /// The control F6 moves to from the tabs (and back from): the content
    /// the tabs are for. Without one, F6 has nowhere to go from the tabs.
    pub fn editor(mut self, editor: Id) -> Self {
        self.editor = Some(editor);
        self
    }

    /// The tabs' height (a control's, by default). A height that is none
    /// (not a number, without end, nothing or less) is not taken, and the
    /// tabs stay a control high.
    pub fn tab_height(mut self, height: f32) -> Self {
        self.height = Some(height).filter(|height| height.is_finite() && *height > 0.0);
        self
    }

    /// The strip, each tab with the [`Tab`](Kind::Tab) kind's inset and gap
    /// and a control high
    pub fn view(self) -> Element<'a, M> {
        let height = self.height.unwrap_or_else(crate::spacing::control_height);
        let ns = self.namespace.clone();
        let ch = TITLE.width_of("0");
        let icon_size = TITLE.letter_sized();
        let minimum = ch * MINIMUM_TITLE_CHARS;
        // The space before a tab's content, and after it where it has no close
        // control, and between its parts. A close control is a nested control
        // sized by its tab: it sits one gap from the tab's end
        let (inset, gap) = (Kind::Tab.inset().left, Kind::Tab.gap());
        let close_end = gap;
        let mut minimums = Vec::new();
        let selected_id = self.model.selected;
        let line_colour = self
            .tabs
            .iter()
            .find(|tab| Some(tab.id) == selected_id)
            .and_then(|tab| tab.identity);
        let mut ids = Vec::new();
        let mut elements = Vec::new();
        for tab in self.tabs {
            let id = Self::tab_id(&ns, tab.id);
            let selected = selected_id == Some(tab.id);
            let hovered = Rc::new(Cell::new(false));
            let title = Emphasis {
                normal: (tab.title)(false).view(Level::Preferred),
                strong: (tab.title)(true).view(Level::Preferred),
                minimum,
                selected,
                hovered: hovered.clone(),
            };
            let mut parts: Vec<Element<'a, M>> = Vec::new();
            let (mut least, mut end) = (inset + minimum, inset);
            if let Some(icon) = tab.icon {
                parts.push(icon.size(icon_size).into());
                least += f32::from(icon_size) + gap;
            }
            parts.push(Element::new(title));
            if let Some(close) = tab.on_close {
                if let Some((width, control)) = &self.close_control {
                    parts.push(control(tab.id, close));
                    least += width + gap;
                } else {
                    parts.push(close_button(Self::close_id(&ns, tab.id), icon_size, close));
                    least += f32::from(icon_size) + gap;
                }
                end = close_end;
            }
            least += end;
            minimums.push(least);
            let row = widget::row::with_children(parts)
                .spacing(gap)
                .width(Length::Fill)
                .height(height)
                .align_y(cosmic::iced::Alignment::Center);
            let button = Pressable::new(row.into(), move |state, theme| {
                tab_paint(selected, line_colour, state, theme)
            })
            .id(id.clone())
            .padding(Padding {
                top: 0.0,
                bottom: 0.0,
                left: inset,
                right: end,
            })
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .at_once()
            .on_press_maybe(Some(tab.on_select))
            .said(Said {
                standing: Standing::Current(selected),
                ..Said::default()
            });
            let lined = Lined::new(button.into(), selected, line_colour).telling(hovered);
            let mut card = vec![engine::child({
                let action = tab.action.clone();
                move |_| TextStyle::Interface.text(action.clone()).into()
            })];
            card.extend(tab.preview);
            let informed = hover_box(
                id.clone(),
                Element::new(lined),
                engine::column_child(card, Kind::InformationCard.gap()),
                vec![AnchorCandidate::new(
                    engine::Side::Below,
                    engine::Alignment::CenterBounded,
                )],
            );
            let element = match &self.decorate {
                Some(decorate) => decorate(tab.id, informed),
                None => informed,
            };
            ids.push(tab.id);
            elements.push(element);
        }
        let count = elements.len();
        // The shared button's Icon look: a control-high square, as every
        // control is tall, its name in a tooltip. Which tabs are hidden is
        // known only by the strip's layout, so that is where the button learns
        // whether there is anything to open
        let overflow = |side: Overflow, root: R| -> Element<'a, M> {
            let (icon, name) = match side {
                Overflow::Left => ("go-previous-symbolic", "Tabs hidden on the left"),
                Overflow::Right => ("go-next-symbolic", "Tabs hidden on the right"),
            };
            let id = Self::overflow_id(&ns, side);
            let shown = self.model.shown.clone();
            let button = Button::icon(
                widget::icon::icon(widget::icon::from_name(icon).handle()),
                name,
                Tip::text(name),
            )
            .id(id.clone())
            .on_press(Toggle)
            .offered_while(move || match side {
                Overflow::Left => shown.get().0 > 0,
                Overflow::Right => shown.get().1 < count,
            });
            trigger(id, root, button)
        };
        let (left, right) = self.roots;
        elements.extend([
            overflow(Overflow::Left, left),
            overflow(Overflow::Right, right),
        ]);
        let focus_ids: Vec<Id> = ids.iter().map(|tab| Self::tab_id(&ns, *tab)).collect();
        let editor = self
            .editor
            .unwrap_or_else(|| Id::new(format!("{ns}:tab-strip-editor")));
        let strip = Element::new(Strip {
            children: elements,
            count,
            minimums,
            ids,
            names: focus_ids.clone(),
            selected: selected_id.and_then(|id| self.model.order.iter().position(|o| *o == id)),
            request: self.model.request,
            shown: self.model.shown.clone(),
            on_reorder: self.on_reorder,
        });
        // F6 between the tabs and what they are for. The keys among the tabs are
        // the strip's own, since the tabs are one stop
        crate::window::focus_regions(
            strip,
            editor,
            vec![crate::focus_regions::Group::new(
                crate::list_navigation::Axis::Horizontal,
                focus_ids,
            )],
        )
    }
}

// --- The strip widget -------------------------------------------------------

struct Strip<'a, M> {
    /// The tabs, then the left and the right overflow button
    children: Vec<Element<'a, M>>,
    count: usize,
    /// The least width each tab is given
    minimums: Vec<f32>,
    ids: Vec<TabId>,
    /// Each tab's identity for the focus
    names: Vec<Id>,
    selected: Option<usize>,
    request: Option<Request>,
    shown: Rc<Cell<(usize, usize)>>,
    on_reorder: Option<Rc<dyn Fn(TabId, usize) -> M + 'a>>,
}

#[derive(Default)]
struct State {
    offset: f32,
    handled: u64,
    viewport_width: f32,
    /// The viewport's left edge within the strip, and its width
    lane: (f32, f32),
    /// Tabs' starts and widths along the strip (not scrolled)
    spans: Vec<(f32, f32)>,
    drag: Option<Drag>,
    /// The tab that had the focus at the last event, or was given it back by a menu
    /// since: only to know when another has it, which is brought into view then
    focused: Option<TabId>,
}

/// Whether the mouse went down on the tab in `tree` and is not up again, wherever
/// it is now. This is for what an application puts round a tab
/// ([`TabStrip::decorate`]), to begin a gesture from: `tree` is the tree of the
/// element it was given. It is so from the moment the tab has heard the press, so
/// it is asked after the tab has been given the event. A press on the tab's close
/// button is that button's, and a finger holds no tab: it may be scrolling.
pub fn is_held(tree: &Tree) -> bool {
    pressable::is_held(tree)
}

/// An operation on a tab of the strip, for which the tab `stop` alone can have the
/// focus: no other tab, and nothing inside a tab. All else that it asks about is
/// there.
struct OneStop<'o> {
    operation: &'o mut dyn Operation,
    stop: &'o Id,
}

impl Operation for OneStop<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let stop = self.stop;
        self.operation
            .traverse(&mut |operation| operate(&mut OneStop { operation, stop }));
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.operation.container(id, bounds);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        (self.operation).scrollable(id, bounds, content, translation, state);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if id == Some(self.stop) {
            self.operation.focusable(id, bounds, state);
        }
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.operation.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        self.operation.custom(id, bounds, state);
    }
}

/// The mouse went down on a tab here, and may drag it
struct Drag {
    origin: Point,
    /// It has gone far enough from there for a drag
    dragging: bool,
}

impl<M> Strip<'_, M> {
    fn hidden_counts(&self, state: &State) -> (usize, usize) {
        geometry::hidden(&state.spans, state.offset, state.lane.1)
    }

    /// The tab that the mouse went down on and has not come up from. The tab
    /// says so itself
    fn held(&self, tabs: &[Tree]) -> Option<usize> {
        tabs.iter().take(self.count).position(pressable::is_held)
    }

    /// Hands `operation` to every tab, in view or not
    fn operate_on_tabs(
        &mut self,
        trees: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let tabs = self.children.iter_mut().zip(trees).zip(layout.children());
        for ((tab, tree), place) in tabs.take(self.count) {
            (tab.as_widget_mut()).operate(tree, place, renderer, operation);
        }
    }

    /// The tab that has the focus
    fn focused(
        &mut self,
        trees: &mut [Tree],
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Option<usize> {
        let mut probe = FocusProbe::default();
        self.operate_on_tabs(trees, layout, renderer, &mut probe);
        let focused = probe.focused?;
        self.names.iter().position(|name| *name == focused)
    }

    /// The tab that is being dragged
    fn dragged(&self, tree: &Tree) -> Option<usize> {
        let drag = tree.state.downcast_ref::<State>().drag.as_ref()?;
        drag.dragging.then(|| self.held(&tree.children)).flatten()
    }

    fn overflowing(&self, state: &State) -> bool {
        state.lane.0 > 0.0 || state.lane.1 < state.spans.last().map_or(0.0, |(s, w)| s + w)
    }

    /// The visible part of tab `index` on screen
    fn tab_bounds(&self, state: &State, origin: Point, index: usize) -> Rectangle {
        let (start, width) = state.spans[index];
        Rectangle::new(
            Point::new(origin.x + state.lane.0 - state.offset + start, origin.y),
            Size::new(width, 0.0),
        )
    }
}

impl<M: Clone + 'static> Widget<M, Theme, Renderer> for Strip<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.children);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let available = limits.max().width;
        let loose = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, limits.max().height));
        // The tabs share the width equally, none narrower than it needs
        let least = self.minimums.iter().copied().fold(0.0_f32, f32::max);
        let count = self.count.max(1) as f32;
        let shared = if available.is_finite() {
            available / count
        } else {
            0.0
        };
        let tab_width = shared.max(least);
        let exact = layout::Limits::new(
            Size::new(tab_width, 0.0),
            Size::new(tab_width, limits.max().height),
        );
        let mut nodes = Vec::new();
        let mut spans = Vec::new();
        let (mut start, mut height) = (0.0_f32, 0.0_f32);
        for (index, child) in self.children.iter_mut().enumerate().take(self.count) {
            let node = child
                .as_widget_mut()
                .layout(&mut tree.children[index], renderer, &exact);
            spans.push((start, node.size().width));
            start += node.size().width;
            height = height.max(node.size().height);
            nodes.push(node);
        }
        let total = start;
        // The overflow buttons: both stand where the tabs overflow
        let mut button_nodes = Vec::new();
        for index in self.count..self.children.len() {
            button_nodes.push(self.children[index].as_widget_mut().layout(
                &mut tree.children[index],
                renderer,
                &loose,
            ));
        }
        let button = button_nodes[0].size().width;
        height = height.max(button_nodes[0].size().height);
        let overflow = available.is_finite() && total > available + 0.5;
        let (lane_start, lane_width) = if overflow {
            (button, (available - 2.0 * button).max(0.0))
        } else {
            (0.0, total)
        };
        let state = tree.state.downcast_mut::<State>();
        // Where the strip is scrolled to
        let range = self
            .selected
            .and_then(|at| spans.get(at).map(|(start, width)| (*start, start + width)));
        let fresh = self
            .request
            .filter(|request| request.seq != state.handled)
            .and_then(|request| {
                let at = self.ids.iter().position(|id| *id == request.tab)?;
                Some((request.seq, request.wanted, spans[at]))
            });
        if let Some((seq, wanted, (start, width))) = fresh {
            state.handled = seq;
            let end = start + width;
            state.offset = match wanted {
                Wanted::Centre => geometry::centre(start, end, total, lane_width),
                Wanted::Reveal => geometry::reveal(state.offset, start, end, total, lane_width),
            };
        } else if (lane_width - state.viewport_width).abs() > 0.5
            && let Some((start, end)) = range
        {
            // Resizing moves only enough to keep the selection in view
            state.offset = geometry::reveal(state.offset, start, end, total, lane_width);
        }
        state.offset = geometry::clamp(state.offset, total, lane_width);
        state.viewport_width = lane_width;
        state.lane = (lane_start, lane_width);
        state.spans = spans.clone();
        let (left, right) = geometry::hidden(&spans, state.offset, lane_width);
        if !crate::layout::is_speculative() {
            self.shown.set((left, right));
        }
        let offset = state.offset;
        let mut children = Vec::new();
        for (node, (start, _)) in nodes.into_iter().zip(&spans) {
            children.push(node.move_to(Point::new(lane_start - offset + start, 0.0)));
        }
        for (index, node) in button_nodes.into_iter().enumerate() {
            let node = if overflow {
                let x = if index == 0 {
                    0.0
                } else {
                    lane_start + lane_width
                };
                node.move_to(Point::new(x, 0.0))
            } else {
                layout::Node::new(Size::ZERO)
            };
            children.push(node);
        }
        let width = if overflow { available } else { total };
        layout::Node::with_children(Size::new(width, height), children)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        // One that gives the focus to a tab by its name is handed them all
        // ([`popup::Wanted`])
        let mut wanted = popup::Wanted::default();
        operation.custom(None, layout.bounds(), &mut wanted);
        let wanted = wanted.0.is_some_and(|name| self.names.contains(&name));
        let mut loan = popup::Loan::default();
        operation.custom(None, layout.bounds(), &mut loan);
        let focused = self.focused(&mut tree.children, layout, renderer);
        // The strip may show no tab as current, and is a stop then too
        let stop = focused.or(self.selected).unwrap_or(0);
        let names = self.names.clone();
        let state = tree.state.downcast_ref::<State>();
        let (hidden_left, hidden_right) = self.hidden_counts(state);
        let overflowing = self.overflowing(state);
        let count = self.count;
        operation.traverse(&mut |operation| {
            for (index, ((child, tree), layout)) in self
                .children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let child = child.as_widget_mut();
                let Some(name) = names.get(index).filter(|_| index < count) else {
                    if layout.bounds().width > 0.0 {
                        child.operate(tree, layout, renderer, operation);
                    }
                    continue;
                };
                // A tab out of view is there for the focus alone
                let hidden = overflowing && (index < hidden_left || index >= hidden_right);
                if wanted {
                    child.operate(tree, layout, renderer, operation);
                } else if index == stop || !hidden {
                    let stop = names.get(stop).unwrap_or(name);
                    let mut operation = OneStop { operation, stop };
                    child.operate(tree, layout, renderer, &mut operation);
                }
            }
        });
        // Nobody moved the focus to where a menu gives it back: it is noted, and
        // nothing is brought into view for it
        if loan == popup::Loan::GivenBack {
            let focused = self.focused(&mut tree.children, layout, renderer);
            let state = tree.state.downcast_mut::<State>();
            state.focused = focused.and_then(|at| self.ids.get(at)).copied();
        }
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
        let bounds = layout.bounds();
        // Before the tab hears that the pointer has come up
        let dragged = self.dragged(tree);
        let (lane_start, lane_width) = tree.state.downcast_ref::<State>().lane;
        let lane = Rectangle::new(
            Point::new(bounds.x + lane_start, bounds.y),
            Size::new(lane_width, bounds.height),
        );
        let clipped = lane.intersection(viewport).unwrap_or_default();
        let overflowing = self.overflowing(tree.state.downcast_ref::<State>());
        let masked = |cursor: mouse::Cursor, region: Rectangle| match cursor.position() {
            Some(at) if region.contains(at) => cursor,
            _ => mouse::Cursor::Unavailable,
        };
        for (index, ((child, tree), layout)) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
        {
            let (cursor, viewport) = if index < self.count {
                (masked(cursor, clipped), &clipped)
            } else if overflowing {
                (cursor, viewport)
            } else {
                continue;
            };
            child.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
        // The keys go among all the tabs, once the tab has had its say
        let mut focused = self.focused(&mut tree.children, layout, renderer);
        if let Some(at) = focused
            && let Some(direction) = Axis::Horizontal.direction(event)
            && !shell.is_event_captured()
        {
            let to = direction.step(at, self.count);
            if let Some(name) = self.names.get(to).cloned() {
                let mut focus = operation::focusable::focus::<()>(name.clone());
                self.operate_on_tabs(&mut tree.children, layout, renderer, &mut focus);
                crate::window::keyboard_target(&name);
                focused = Some(to);
            }
            shell.capture_event();
            crate::frames::redraw(shell, crate::frames::Kind::Change);
        }
        let held = self.held(&tree.children);
        let state = tree.state.downcast_mut::<State>();
        // Another tab has the focus, by one of those keys, by Tab or from the
        // application: it is brought into view. One that has it back from a menu is
        // noted already (see `operate`)
        let now = focused.and_then(|at| self.ids.get(at)).copied();
        if std::mem::replace(&mut state.focused, now) != now
            && let Some((start, width)) = focused.and_then(|at| state.spans.get(at)).copied()
        {
            let total = state
                .spans
                .last()
                .map_or(0.0, |(start, width)| start + width);
            let offset = geometry::reveal(state.offset, start, start + width, total, state.lane.1);
            if (offset - state.offset).abs() > f32::EPSILON {
                state.offset = offset;
                shell.invalidate_layout();
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            }
        }
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && overflowing
            && !shell.is_event_captured()
            && cursor.is_over(bounds)
        {
            // The wheel scrolls the strip sideways, selecting nothing
            let (x, y) = match *delta {
                mouse::ScrollDelta::Lines { x, y } => (x * WHEEL_LINE, y * WHEEL_LINE),
                mouse::ScrollDelta::Pixels { x, y } => (x, y),
            };
            let total = state
                .spans
                .last()
                .map_or(0.0, |(start, width)| start + width);
            let moved = geometry::clamp(state.offset - (x + y), total, state.lane.1);
            if (moved - state.offset).abs() > f32::EPSILON {
                state.offset = moved;
                shell.invalidate_layout();
                crate::frames::redraw(shell, crate::frames::Kind::Change);
            }
            shell.capture_event();
            return;
        }
        if matches!(
            event,
            Event::Dnd(cosmic::iced::clipboard::dnd::DndEvent::Source(
                cosmic::iced::clipboard::dnd::SourceEvent::Finished
                    | cosmic::iced::clipboard::dnd::SourceEvent::Cancelled
            ))
        ) {
            // A drag the app lifted out of the strip has ended
            state.drag = None;
        }
        let over = |state: &State, at: Point| {
            if !clipped.contains(at) {
                return None;
            }
            (0..self.count).find(|&index| {
                let tab = self.tab_bounds(state, bounds.position(), index);
                at.x >= tab.x && at.x < tab.x + tab.width
            })
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                state.drag = held.and(cursor.position()).map(|origin| Drag {
                    origin,
                    dragging: false,
                });
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if held.is_some()
                    && let Some(drag) = &mut state.drag
                {
                    drag.dragging |= self.on_reorder.is_some()
                        && position.distance(drag.origin) >= DRAG_THRESHOLD;
                    crate::frames::redraw(shell, crate::frames::Kind::Change);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.drag = None;
                if let Some(dragged) = dragged {
                    // Within the visible tabs only
                    let target = cursor.position().and_then(|at| over(state, at));
                    if let (Some(target), Some(reorder)) = (target, &self.on_reorder)
                        && target != dragged
                        && let Some(tab) = self.ids.get(dragged)
                    {
                        shell.publish(reorder(*tab, target));
                    }
                    shell.capture_event();
                    crate::frames::redraw(shell, crate::frames::Kind::Change);
                }
            }
            _ => {}
        }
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
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let lane = Rectangle::new(
            Point::new(bounds.x + state.lane.0, bounds.y),
            Size::new(state.lane.1, bounds.height),
        );
        let Some(clip) = lane.intersection(viewport) else {
            return;
        };
        let cursor_in = match cursor.position() {
            Some(at) if clip.contains(at) => cursor,
            _ => mouse::Cursor::Unavailable,
        };
        renderer.with_layer(clip, |renderer| {
            for (index, layout) in layout.children().take(self.count).enumerate() {
                self.children[index].as_widget().draw(
                    &tree.children[index],
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor_in,
                    &clip,
                );
            }
        });
        if let Some(dragged) = self.dragged(tree)
            && let Some(at) = cursor.position()
            && let Some(target) = (0..self.count).find(|&index| {
                let tab = self.tab_bounds(state, bounds.position(), index);
                clip.contains(at) && at.x >= tab.x && at.x < tab.x + tab.width
            })
            && target != dragged
        {
            let tab = self.tab_bounds(state, bounds.position(), target);
            let x = if target > dragged {
                tab.x + tab.width
            } else {
                tab.x
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(
                        Point::new(x - 1.0, bounds.y),
                        Size::new(2.0, bounds.height),
                    ),
                    snap: true,
                    ..Default::default()
                },
                Color::from(theme.cosmic().accent_color()),
            );
        }
        if self.overflowing(state) {
            let buttons = self.children.iter().zip(&tree.children);
            for ((button, tree), layout) in buttons.zip(layout.children()).skip(self.count) {
                button
                    .as_widget()
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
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
        let state = tree.state.downcast_ref::<State>();
        if self.dragged(tree).is_some() {
            return mouse::Interaction::Grabbing;
        }
        let overflowing = self.overflowing(state);
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
            .filter(|(index, _)| *index < self.count || overflowing)
            .map(|(_, ((child, tree), layout))| {
                child
                    .as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let state = tree.state.downcast_ref::<State>();
        let overflowing = self.overflowing(state);
        let count = self.count;
        let overlays: Vec<_> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter(|(index, _)| *index < count || overflowing)
            .filter_map(|(_, ((child, state), layout))| {
                child
                    .as_widget_mut()
                    .overlay(state, layout, renderer, viewport, translation)
            })
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }

    /// The tabs in view, and the buttons to the others
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let state = tree.state.downcast_ref::<State>();
        let (hidden_left, hidden_right) = self.hidden_counts(state);
        let overflowing = self.overflowing(state);
        let shown = |index: usize| match index < self.count {
            true => !overflowing || (hidden_left..hidden_right).contains(&index),
            false => overflowing,
        };
        iced_accessibility::A11yTree::join(
            self.children
                .iter()
                .zip(&tree.children)
                .zip(layout.children())
                .enumerate()
                .filter(|(index, _)| shown(*index))
                .map(|(_, ((child, tree), layout))| {
                    child.as_widget().a11y_nodes(layout, tree, cursor)
                }),
        )
    }
}

// --- A tab's parts ----------------------------------------------------------

/// A tab's own close button: the icon alone, in the tab's words' colour and as
/// large as the tab's own icon, with no fill in any state. The keyboard does not
/// come to it ([`OneStop`])
fn close_button<'a, M: Clone + 'a>(id: Id, size: u16, close: M) -> Element<'a, M> {
    let icon = widget::icon::icon(widget::icon::from_name("window-close-symbolic").handle());
    let look = |_: PressState, theme: &Theme| Paint {
        background: None,
        overlay: None,
        text: Ink::HolderWords,
        icon: Ink::HolderWords,
        border: None,
        corners: theme.cosmic().radius_s(),
    };
    Element::new(
        Pressable::new(icon.size(size).into(), look)
            .id(id)
            .on_press_maybe(Some(close))
            .said(Said {
                name: Some("Close".into()),
                ..Said::default()
            }),
    )
}

/// What a tab's words, icon and close control are drawn in: its colour for the
/// selected tab, the container's text for the others, as COSMIC's tab bar
pub(crate) fn content_colour(theme: &Theme, selected: bool, identity: Option<Color>) -> Color {
    if selected {
        identity.unwrap_or_else(|| Color::from(theme.cosmic().accent_text_color()))
    } else {
        Color::from(theme.current_container().component.on)
    }
}

/// What a tab draws, as COSMIC's tab bar does: a wash with its top corners
/// rounded, a fifth of the neutral for the selected tab and a third for the one
/// under the pointer. The second replaces the first and does not add to it: only
/// the tab under the pointer has it, and it is the same selected or not
fn tab_paint(selected: bool, identity: Option<Color>, state: PressState, theme: &Theme) -> Paint {
    let cosmic = theme.cosmic();
    let alpha = match state {
        PressState::Hovered | PressState::Pressed => Some(0.3),
        PressState::Rest | PressState::Disabled => selected.then_some(0.2),
    };
    let ink = Ink::Colour(content_colour(theme, selected, identity));
    let [left, right, ..] = cosmic.corner_radii.radius_s;
    Paint {
        background: alpha.map(|a| Color {
            a,
            ..Color::from(cosmic.palette.neutral_5)
        }),
        overlay: None,
        text: ink,
        icon: ink,
        border: None,
        corners: [left, right, 0.0, 0.0],
    }
}

/// A tab over its line, which lies under the tab's wash as in COSMIC's tab bar:
/// a thick one under the selected tab, a thin one under the others
pub(crate) struct Lined<'a, M> {
    content: Element<'a, M>,
    selected: bool,
    /// The colour of the lines: the selected tab's identity, the strip's
    /// accent for them all as COSMIC's tab bar draws them
    line: Option<Color>,
    hovered: Rc<Cell<bool>>,
}

impl<'a, M> Lined<'a, M> {
    pub(crate) fn new(content: Element<'a, M>, selected: bool, line: Option<Color>) -> Self {
        Self {
            content,
            selected,
            line,
            hovered: Rc::default(),
        }
    }

    /// It keeps in `hovered` whether the pointer is over the tab, for the tab's
    /// title, which is emphasised then and knows only its own box
    fn telling(mut self, hovered: Rc<Cell<bool>>) -> Self {
        self.hovered = hovered;
        self
    }
}

impl<M> Widget<M, Theme, Renderer> for Lined<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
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
        let over = cursor.is_over(layout.bounds());
        if over != self.hovered.replace(over) {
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
        let bounds = layout.bounds();
        self.hovered.set(cursor.is_over(bounds));
        let thick = if self.selected { UNDERLINE } else { THIN_LINE };
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle::new(
                    Point::new(bounds.x, bounds.y + bounds.height - thick),
                    Size::new(bounds.width, thick),
                ),
                snap: true,
                ..Default::default()
            },
            self.line
                .unwrap_or_else(|| Color::from(theme.cosmic().accent_text_color())),
        );
        self.content.as_widget().draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

/// A title's room: all that its tab gives it, and never less than the
/// minimum. Its box is laid out in both weights at that width, so that
/// hovering never reflows the strip; the selected or hovered tab shows the
/// emphasised one.
struct Emphasis<'a, M> {
    normal: Element<'a, M>,
    strong: Element<'a, M>,
    minimum: f32,
    selected: bool,
    hovered: Rc<Cell<bool>>,
}

impl<M> Emphasis<'_, M> {
    fn emphasised(&self) -> bool {
        self.selected || self.hovered.get()
    }
}

impl<M> Widget<M, Theme, Renderer> for Emphasis<'_, M> {
    fn tag(&self) -> tree::Tag {
        struct EmphasisTree;
        tree::Tag::of::<EmphasisTree>()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.normal), Tree::new(&self.strong)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.normal, &mut self.strong]);
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let offered = limits.max().width;
        let width = if offered.is_finite() {
            offered.max(self.minimum)
        } else {
            self.minimum
        };
        let exact = layout::Limits::new(Size::new(width, 0.0), Size::new(width, f32::INFINITY));
        let strong = self
            .strong
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &exact);
        let normal = self
            .normal
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &exact);
        // An even height, its text at the top: centred in a tab, it sits as
        // libcosmic's tab bar sets a title, whole pixels from the top
        let height = (strong.size().height.max(normal.size().height) / 2.0).ceil() * 2.0;
        layout::Node::with_children(Size::new(width, height), vec![normal, strong])
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut layouts = layout.children();
        let (Some(normal), Some(strong)) = (layouts.next(), layouts.next()) else {
            return;
        };
        let (element, tree, layout) = if self.emphasised() {
            (&mut self.strong, &mut tree.children[1], strong)
        } else {
            (&mut self.normal, &mut tree.children[0], normal)
        };
        element
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        let mut layouts = layout.children();
        let (Some(normal), Some(strong)) = (layouts.next(), layouts.next()) else {
            return;
        };
        let (element, tree, layout) = if self.emphasised() {
            (&mut self.strong, &mut tree.children[1], strong)
        } else {
            (&mut self.normal, &mut tree.children[0], normal)
        };
        element.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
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
        let mut layouts = layout.children();
        let (Some(normal), Some(strong)) = (layouts.next(), layouts.next()) else {
            return;
        };
        let (element, tree, layout) = if self.emphasised() {
            (&self.strong, &tree.children[1], strong)
        } else {
            (&self.normal, &tree.children[0], normal)
        };
        element
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    /// The words, once: those of the title that shows
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        let titles = [&self.normal, &self.strong];
        let mut titles = titles
            .into_iter()
            .zip(&tree.children)
            .zip(layout.children());
        titles
            .nth(usize::from(self.emphasised()))
            .map_or_else(Default::default, |((title, tree), layout)| {
                title.as_widget().a11y_nodes(layout, tree, cursor)
            })
    }
}

#[cfg(test)]
#[path = "tab_strip_tests.rs"]
mod tests;
