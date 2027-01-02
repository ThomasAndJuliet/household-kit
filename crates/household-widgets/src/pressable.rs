// SPDX-License-Identifier: GPL-3.0-only

//! The one widget under every button of the kit: something that is pressed
//! ([`Press`]), with a content, a box and a look.
//!
//! [`Button`](crate::button::Button) and
//! [`NavigationButton`](crate::navigation_style::NavigationButton) are this
//! widget with different contents, boxes and looks. They decide those and
//! nothing of how a button behaves, which is all here.
//!
//! # What it is made of
//!
//! It has **one child**, its content, inside a padding. The child has the
//! size it wants in the room it is given. In a box larger than that it stands
//! at the start or in the middle ([`align_x`](Pressable::align_x)), and in
//! the middle of the height. The whole box is the target.
//!
//! Its **look** is a function from its [`State`] and the theme to a
//! [`Paint`]. The state is worked out from what is so now (whether it has a
//! message, where the pointer is, whether a press stands on it) and is
//! nowhere set. A press by a key has no pressed look: it is over as the key
//! goes down. A button that opens a menu is drawn pressed while the menu is
//! open, which the window tells it ([`MenuOpen`]), unless its holder has another
//! word for that ([`shown_as`](Pressable::shown_as)).
//!
//! Without a message it is **disabled**: it is drawn so, and nothing acts on
//! it. A disabled button is no stop for the keyboard. What a person comes to by
//! the arrows, among others of its kind, is one all the same, and says there
//! why it cannot be had ([`always_a_stop`](Pressable::always_a_stop)).
//!
//! # Events
//!
//! The content hears an event first, and what it takes is not the button's to
//! act on. Nor is a press on a control in the content that takes nothing, because it
//! is disabled: a person who presses a row's Remove while it cannot be used does not
//! mean to open the row. So the button is not lit there either, and the shape of the
//! pointer over a control is the control's. Then [`Press`] says whether the button acts, and to act is to
//! publish the message. That is as the pointer comes up on it, or for one that
//! acts [at once](Pressable::at_once) as the mouse goes down. An entry that
//! can be dragged may have another message for the moment the pointer goes down
//! on it ([`on_press_down_maybe`](Pressable::on_press_down_maybe)), and with
//! that one alone it can be taken hold of and not pressed ([`Can`]). A frame is
//! asked when the state or the outline is not what it was at the last event.
//!
//! One case shows where the state comes from the pointer and not from the
//! press alone. A layer over the window can take the release of a press, and
//! the button never hears it. The press then stands, and the button looks
//! pressed whenever the pointer is over it, until the pointer goes down again
//! or leaves the window.
//!
//! # How it is drawn
//!
//! The fill, the wash over it, the content, the border over the content, and
//! where the keyboard's focus shows the household's outline over that
//! ([`keyboard_target`]), chosen against the fill just drawn. What the button
//! draws itself is inside its box. The content is given the part of the box
//! that shows as its viewport, and nothing cuts it there: a content that draws
//! beyond its viewport is drawn outside the button, and is a design error.
//!
//! What holds a button can have two words in this. Of one that is
//! [`joined`](Pressable::joined) to others the holder draws the border and the
//! outline, over all of them. And the holder can say which state a button is
//! shown in, from the state it is in and whether its menu is open
//! ([`shown_as`](Pressable::shown_as)).
//!
//! # Assistive technology
//!
//! It is one node: a button, a combo box where it shows what is chosen from
//! the list it opens, or a radio button where it is one of a few to choose
//! from; its name, whether it is chosen or current, or what it shows and hides
//! is there ([`Standing`]), whether it is disabled and why, and whether what it
//! does is under way ([`Said`]). The words of its content add no node of their
//! own, or they would be read twice, nor does a picture without a name; the controls
//! in it and what a picture says are under it, or nobody could come to them. Only where it was given no name is all of its
//! content under it, whose words name it then.

use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget};
use cosmic::iced::advanced::{layout, mouse, overlay, renderer};
use cosmic::iced::{Alignment, Background, Border, Color, Event, Length, Padding};
use cosmic::iced::{Point, Rectangle, Size, Vector, touch, window};
use cosmic::{Element, Renderer, Theme};
use std::cell::Cell;

use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::forward::InChild;
use crate::frames::{self, Kind};
use crate::keyboard_target;
use crate::press::{Can, Heard, IsControl, Pointer, Press, RowSelect};
use crate::reading::selecting::{Around, within};

/// A button's state as its paint shows it. None of these changes its size
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Rest,
    Hovered,
    Pressed,
    Disabled,
}

/// What a button's look draws in one state. An application's tests read it
/// to say what they expect ([`button::paint`](crate::button::paint),
/// [`navigation_style::paint`](crate::navigation_style::paint))
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// The fill inside the button's box: a filled look's fill, or a wash
    pub background: Option<Color>,
    /// A wash laid over the fill (a selected Icon's hover and press)
    pub overlay: Option<Color>,
    /// The words' colour
    pub text: Ink,
    /// The symbolic icons' colour
    pub icon: Ink,
    /// A border drawn inside the box (Secondary's)
    pub border: Option<Stroke>,
    /// The radii of the box's corners: top left, top right, bottom right,
    /// bottom left
    pub corners: [f32; 4],
}

/// What the words or the symbolic icons of a button are drawn in. What holds a
/// button draws words in one colour and icons in another, and a paint does not
/// know them: a window's header fades both while the window is behind others
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// The colour of the holder's words
    HolderWords,
    /// The colour of the holder's icons
    HolderIcons,
    Colour(Color),
}

impl Ink {
    fn colour(self, holder: &renderer::Style) -> Color {
        match self {
            Self::HolderWords => holder.text_color,
            Self::HolderIcons => holder.icon_color,
            Self::Colour(colour) => colour,
        }
    }
}

/// A border: its colour, and how far in from the box's edge it reaches
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
}

impl Paint {
    /// The one colour the box shows, its wash laid over its fill, or `None`
    /// where the fill is none or lets what is under it through. The
    /// keyboard's outline is chosen against it
    pub(crate) fn solid(&self) -> Option<Color> {
        let fill = self.background.filter(|fill| fill.a >= 1.0)?;
        Some(self.overlay.map_or(fill, |wash| {
            crate::kept::flat(Background::Color(wash), fill)
        }))
    }
}

/// What a button says to assistive technology beside being a button
#[derive(Default)]
pub(crate) struct Said {
    pub(crate) name: Option<String>,
    pub(crate) standing: Standing,
    /// Why it is disabled, or what stands under it in a form
    pub(crate) reason: Option<String>,
    /// What it does is being done now, so it does nothing more
    #[cfg_attr(
        not(feature = "a11y"),
        expect(dead_code, reason = "assistive technology alone is told it")
    )]
    pub(crate) under_way: bool,
}

/// How many of the things that a tickbox stands for are ticked
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ticks {
    Off,
    On,
    /// Some of the boxes under it are, and some are not
    Some,
}

/// What a button is among others, beside what it does
#[derive(Clone, Default)]
#[cfg_attr(
    not(feature = "a11y"),
    expect(dead_code, reason = "only assistive technology reads it")
)]
pub(crate) enum Standing {
    /// It does something and is neither on nor off
    #[default]
    Plain,
    /// It can be chosen, or on, and now is or is not
    Chosen(bool),
    /// It goes to a place, which is the one being read or is not
    Current(bool),
    /// It shows and hides something of the page, which is there now or is not.
    /// A button with a menu says so of the menu by itself
    Opens(bool),
    /// A heading in the page outline, optionally opening a group.
    Heading { level: usize, open: Option<bool> },
    /// It opens a list to choose from, and shows what is chosen: a combo box
    /// to assistive technology, with this for its value, and not a button
    Shows(String),
    /// It is one of a few of which one at most is chosen, and is that one or
    /// is not: a radio button to assistive technology, and not a button. What
    /// holds them all says that they are one group
    OneOf(bool),
    /// It is ticked, or is not, or some of what it stands for is: a tickbox to
    /// assistive technology, and not a button
    Ticked(Ticks),
}

/// The state a button is drawn in, from the one it is in and whether its menu is
/// open
pub(crate) type ShownAs<'a> = Box<dyn Fn(State, bool) -> State + 'a>;
type Look<'a> = Box<dyn Fn(State, &Theme) -> Paint + 'a>;

/// Something that is pressed (see the module's documentation)
pub(crate) struct Pressable<'a, M> {
    id: Id,
    content: Element<'a, M>,
    look: Look<'a>,
    /// What a press publishes
    message: Option<M>,
    /// What the pointer's going down on it publishes. With neither message
    /// it is disabled
    on_down: Option<M>,
    /// What a Ctrl+click or Shift+click publishes
    on_select: Option<Box<dyn Fn(RowSelect) -> M + 'a>>,
    /// Passive row shell: no plain press and no Tab stop of its own, only
    /// visually disabled when `passive_disabled` is set
    passive: bool,
    passive_disabled: bool,
    /// Reveals [`RevealOnRow`] descendants while hovered or any descendant
    /// holds keyboard focus
    reveals: bool,
    /// The mouse's going down is the press, and publishes the message
    at_once: bool,
    /// The focus can come to it though it is disabled
    always_a_stop: bool,
    /// Asked at each event and each frame: while it says no, the button is
    /// disabled
    offered: Option<Box<dyn Fn() -> bool + 'a>>,
    padding: Padding,
    width: Length,
    height: Length,
    align_x: Alignment,
    /// What holds it draws its border and the keyboard's outline
    joined: bool,
    shown_as: ShownAs<'a>,
    said: Said,
}

impl<'a, M> Pressable<'a, M> {
    /// `content` in a box of its own size, disabled, drawn by `look`
    pub(crate) fn new(content: Element<'a, M>, look: impl Fn(State, &Theme) -> Paint + 'a) -> Self {
        Self {
            id: Id::unique(),
            content,
            look: Box::new(look),
            message: None,
            on_down: None,
            on_select: None,
            passive: false,
            passive_disabled: false,
            reveals: false,
            at_once: false,
            always_a_stop: false,
            offered: None,
            padding: Padding::ZERO,
            width: Length::Shrink,
            height: Length::Shrink,
            align_x: Alignment::Start,
            joined: false,
            shown_as: Box::new(|own, open| if open { State::Pressed } else { own }),
            said: Said::default(),
        }
    }

    pub(crate) fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    pub(crate) fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.message = message;
        self
    }

    pub(crate) fn on_press_down_maybe(mut self, message: Option<M>) -> Self {
        self.on_down = message;
        self
    }

    /// Publishes what `select` makes of a Ctrl+click or Shift+click on this
    /// box (even on a passive container whose plain click does nothing).
    pub(crate) fn on_select_maybe(
        mut self,
        select: Option<Box<dyn Fn(RowSelect) -> M + 'a>>,
    ) -> Self {
        self.on_select = select;
        self
    }

    /// Marks this as a passive row shell: plain clicks do nothing, it is not a
    /// Tab stop, and it is drawn disabled only when `disabled` is true.
    pub(crate) fn passive(mut self, disabled: bool) -> Self {
        self.passive = true;
        self.passive_disabled = disabled;
        self
    }

    /// Reveals [`RevealOnRow`] descendants while the pointer is over this box
    /// or keyboard focus sits on this box or any control inside it.
    pub(crate) fn reveals(mut self) -> Self {
        self.reveals = true;
        self
    }

    /// It acts as the mouse goes down on it, as a tab does, which is gone to
    /// at once and can be dragged from there. A finger, a key and assistive
    /// technology do the same as ever: each way of pressing it publishes the
    /// one message
    pub(crate) fn at_once(mut self) -> Self {
        self.at_once = true;
        self
    }

    /// The focus can come to it though it is disabled: a menu's row or a choice,
    /// which a person comes to by the arrows and which says why it cannot be
    /// had. It has the outline then, and a key does nothing
    pub(crate) fn always_a_stop(mut self) -> Self {
        self.always_a_stop = true;
        self
    }

    /// The button is disabled while `offered` says no: for one whose holder
    /// knows only by its layout whether there is anything to press it for
    pub(crate) fn offered_while(mut self, offered: impl Fn() -> bool + 'a) -> Self {
        self.offered = Some(Box::new(offered));
        self
    }

    pub(crate) fn padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }

    pub(crate) fn width(mut self, width: Length) -> Self {
        self.width = width;
        self
    }

    pub(crate) fn height(mut self, height: Length) -> Self {
        self.height = height;
        self
    }

    /// Where the content stands in a box wider than it
    pub(crate) fn align_x(mut self, align_x: Alignment) -> Self {
        self.align_x = align_x;
        self
    }

    /// It is one of boxes that stand together as one, and what holds them
    /// draws the borders of all: its look's border, and the keyboard's
    /// outline, which the holder asks for with [`outlined`]
    pub(crate) fn joined(mut self, joined: bool) -> Self {
        self.joined = joined;
        self
    }

    /// It is drawn in the state that `shown` gives, from the state it is in and
    /// whether the menu it opens is open. Without this word it is pressed while
    /// its menu is open, and in its own state else. One whose look has a word of
    /// its own for an open menu (a folder's row), or none (a dropdown), goes on
    /// answering the pointer: `|own, _| own`. One that is lit together with
    /// another button (a split button's action) has that button's state from its
    /// holder.
    ///
    /// It is asked as the button is drawn, and a disabled button is drawn
    /// disabled without asking. What a press does goes by the button's own state
    /// as ever
    pub(crate) fn shown_as(mut self, shown: impl Fn(State, bool) -> State + 'a) -> Self {
        self.shown_as = Box::new(shown);
        self
    }

    pub(crate) fn said(mut self, said: Said) -> Self {
        self.said = said;
        self
    }

    /// Whether a press of it means anything
    fn has_a_use(&self) -> bool {
        self.message.is_some() || self.on_down.is_some() || self.on_select.is_some()
    }

    /// What there is to do with it now
    fn can(&self) -> Can {
        if self.passive || !self.offered.as_ref().is_none_or(|offered| offered()) {
            Can::Nothing
        } else if self.message.is_some() {
            match self.at_once {
                true => Can::ActAtOnce,
                false => Can::Act,
            }
        } else if self.on_down.is_some() {
            Can::TakeHold
        } else {
            Can::Nothing
        }
    }

    fn can_select(&self) -> bool {
        self.on_select.is_some()
            && !self.passive_disabled
            && self.offered.as_ref().is_none_or(|offered| offered())
    }

    fn is_enabled(&self) -> bool {
        if self.passive {
            !self.passive_disabled
        } else {
            self.can() != Can::Nothing
        }
    }

    /// The state it is in while the pointer is `over` it or is not. Over a control
    /// in it that is disabled it is at rest, as a press there does nothing
    fn state_now(&self, kept: &Kept, over: bool) -> State {
        if !self.is_enabled() {
            State::Disabled
        } else if self.passive || !over {
            State::Rest
        } else if kept.press.is_down() {
            State::Pressed
        } else if kept.control == Some(IsControl::Disabled) {
            State::Rest
        } else {
            State::Hovered
        }
    }

    /// The state it is drawn in, where `own` is the one it is in and `menu`
    /// says whether its menu is open
    fn drawn_in(&self, own: State, menu: &MenuOpen) -> State {
        match own {
            State::Disabled => own,
            _ => (self.shown_as)(own, menu.0 == Some(true)),
        }
    }
}

/// What it remembers from one view to the next
struct Kept {
    press: Press,
    menu: MenuOpen,
    /// The control in it that the pointer was over at the last event: only an
    /// operation finds it, and what is drawn is asked where none can be made
    control: Option<IsControl>,
    /// Its state at the last event: only to know when that changes, and a
    /// frame is due. What is drawn goes by what is so then
    shown: State,
    /// Whether hover/focus-revealed controls inside this row were visible at
    /// the last event
    revealed: bool,
}

/// Whether the menu a button opens is open, or `None` where it opens none. What
/// makes a button an opener tells it, as the window is traversed: each button
/// hands this to every operation ([`Operation::custom`]).
///
/// It is kept here, and not asked of the window's registry of what is open,
/// since the button cannot ask there for itself. A control that asks for the
/// nearest menu is in the registry by another identity than its button's
/// ([`crate::popup::Ident`]); the registry does not say that a button whose
/// menu is closed opens one; and assistive technology's nodes are asked for
/// where no window is at hand
#[derive(Default)]
pub(crate) struct MenuOpen(pub(crate) Option<bool>);

/// What is kept of the button in `tree`, the tree of an element that holds one
fn kept(tree: &Tree) -> Option<&Kept> {
    if tree.tag != tree::Tag::of::<Kept>() {
        return tree.children.iter().find_map(kept);
    }
    // While the toolkit compares the trees with a new view, what a widget with a name
    // keeps is not in its tree until it has met that widget again
    match &tree.state {
        tree::State::Some(state) => state.downcast_ref(),
        tree::State::None => None,
    }
}

/// Whether the button in `tree` shows the keyboard's outline
pub(crate) fn outlined(tree: &Tree) -> bool {
    kept(tree).is_some_and(|kept| kept.press.outlined())
}

/// Whether the mouse went down on the button in `tree` and is not up again,
/// wherever it is now: what holds the button drags it while that is so. A press
/// that something in the button took for itself is not the button's
pub(crate) fn is_held(tree: &Tree) -> bool {
    kept(tree).is_some_and(|kept| kept.press.is_held())
}

/// Whether the button in `tree` has the keyboard's focus, shown or not
pub(crate) fn has_focus(tree: &Tree) -> bool {
    kept(tree).is_some_and(|kept| kept.press.has_focus())
}

/// Whether this `tree` or any [`Pressable`] nested inside it holds the
/// keyboard's focus.
pub(crate) fn any_has_focus(tree: &Tree) -> bool {
    let here = tree.tag == tree::Tag::of::<Kept>()
        && match &tree.state {
            tree::State::Some(state) => state
                .downcast_ref::<Kept>()
                .is_some_and(|kept| kept.press.has_focus()),
            tree::State::None => false,
        };
    here || tree.children.iter().any(any_has_focus)
}

thread_local! {
    /// Whether the enclosing row is currently hovered or contains keyboard focus,
    /// read by [`RevealOnRow`] during `update`, `draw`, `mouse_interaction` and `overlay`.
    static ROW_REVEALED: Cell<bool> = const { Cell::new(false) };
}

struct RevealGuard(bool);

impl RevealGuard {
    fn enter(revealed: bool) -> Self {
        Self(ROW_REVEALED.with(|cell| cell.replace(revealed)))
    }
}

impl Drop for RevealGuard {
    fn drop(&mut self) {
        ROW_REVEALED.with(|cell| cell.set(self.0));
    }
}

fn row_is_revealed() -> bool {
    ROW_REVEALED.with(Cell::get)
}

/// What occupies a control's place until it is revealed. It is paint
/// alone, so the control keeps its tree, keyboard stop and accessible name.
type AtRest<'a> = Box<dyn Fn(&mut Renderer, &Theme, &renderer::Style, Rectangle, &Rectangle) + 'a>;

/// Keeps a child's layout room and keyboard Tab stop while drawing only when
/// `always_shown` is true or the enclosing row has revealed it
/// ([`Pressable::reveals`]).
///
/// One rule for events while hidden: the child still hears every event, but
/// with `mouse::Cursor::Unavailable`, so an earlier press ends cleanly when
/// released off the row, assistive-technology clicks still arrive, and neither
/// a mouse nor a finger can start a new pointer press on an unseen control.
pub(crate) struct RevealOnRow<'a, M> {
    content: Element<'a, M>,
    always_shown: bool,
    at_rest: Option<AtRest<'a>>,
}

impl<'a, M> RevealOnRow<'a, M> {
    pub(crate) fn new(content: Element<'a, M>, always_shown: bool) -> Self {
        Self {
            content,
            always_shown,
            at_rest: None,
        }
    }

    pub(crate) fn at_rest(mut self, draw: AtRest<'a>) -> Self {
        self.at_rest = Some(draw);
        self
    }

    fn is_shown(&self) -> bool {
        self.always_shown || row_is_revealed()
    }
}

/// Forwards every operation except [`IsControl`] checks while a reveal slot is
/// hidden, so a finger tap on an unseen toggle does not block the enclosing
/// row while Tab and focus operations still find the toggle.
struct HideControl<'o>(&'o mut dyn Operation);

impl Operation for HideControl<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.0
            .traverse(&mut |operation| operate(&mut HideControl(operation)));
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.0.container(id, bounds);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
    ) {
        self.0.focusable(id, bounds, state);
    }
    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        self.0
            .scrollable(id, bounds, content_bounds, translation, state);
    }
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::TextInput,
    ) {
        self.0.text_input(id, bounds, state);
    }
    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.0.text(id, bounds, text);
    }
    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if !state.is::<IsControl>() {
            self.0.custom(id, bounds, state);
        }
    }
    fn finish(&self) -> cosmic::iced::advanced::widget::operation::Outcome<()> {
        self.0.finish()
    }
}

impl<M> Widget<M, Theme, Renderer> for RevealOnRow<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, size_hint, layout, drag_destinations);

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let shown = self.is_shown();
        let content = self.content.as_widget_mut();
        if shown {
            content.operate_in(&mut tree.children, layout, renderer, operation);
        } else {
            let mut hidden = HideControl(operation);
            content.operate_in(&mut tree.children, layout, renderer, &mut hidden);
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
        let effective = if self.is_shown() {
            cursor
        } else {
            mouse::Cursor::Unavailable
        };
        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            effective,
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
        if self.is_shown() {
            self.content.as_widget().draw_in(
                &tree.children,
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        } else if let Some(draw) = &self.at_rest {
            draw(renderer, theme, style, layout.bounds(), viewport);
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
        if self.is_shown() {
            self.content.as_widget().mouse_interaction_in(
                &tree.children,
                layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::default()
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        if self.is_shown() {
            self.content.as_widget_mut().overlay_in(
                &mut tree.children,
                layout,
                renderer,
                viewport,
                translation,
            )
        } else {
            None
        }
    }

    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content
            .as_widget()
            .a11y_nodes_in(layout, &tree.children, cursor)
    }
}

/// The button in `tree` has the keyboard's focus from now on. What had it is to have
/// lost it: this is for what holds several buttons ([`crate::one_stop`])
pub(crate) fn take_focus(tree: &mut Tree) {
    fn kept_mut(tree: &mut Tree) -> Option<&mut Kept> {
        if tree.tag != tree::Tag::of::<Kept>() {
            return tree.children.iter_mut().find_map(kept_mut);
        }
        match &mut tree.state {
            tree::State::Some(state) => state.downcast_mut(),
            tree::State::None => None,
        }
    }
    if let Some(kept) = kept_mut(tree) {
        kept.press.take_focus();
    }
}

/// Whether the menu that the button in `tree` opens is open
pub(crate) fn menu_is_open(tree: &Tree) -> bool {
    kept(tree).is_some_and(|kept| kept.menu.0 == Some(true))
}

/// The content's place in the button's `layout`
fn content_in(layout: Layout<'_>) -> Option<Layout<'_>> {
    let content = layout.children().next()?;
    Some(content.with_virtual_offset(layout.virtual_offset()))
}

/// Looks for a control at a point ([`IsControl`]): the innermost there, which is the
/// last to say so
struct ControlAt {
    point: Point,
    found: Option<IsControl>,
}

leaves_the_focus!(ControlAt);
impl LeavesTheFocus for ControlAt {
    fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        if let Some(is) = state.downcast_ref::<IsControl>()
            && bounds.contains(self.point)
        {
            self.found = Some(*is);
        }
    }
}

/// Leaves of what the content tells assistive technology what is no words, which the
/// button's name says. A picture with a name stays, as it says what the button's does
/// not (that an answer is waited for), and so does what holds other nodes, as they
/// would be nowhere without it
#[cfg(feature = "a11y")]
fn without_words(mut told: iced_accessibility::A11yTree) -> iced_accessibility::A11yTree {
    use iced_accessibility::accesskit::Role;
    told.root_mut().retain(|node| {
        let node = node.node();
        let says_no_more = match node.role() {
            Role::Paragraph | Role::Label => true,
            Role::Image => node.label().is_none(),
            _ => false,
        };
        !says_no_more || !node.children().is_empty()
    });
    told
}

impl<M: Clone> Pressable<'_, M> {
    /// The control in the content that the pointer is over, disabled or not
    fn control_under(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> Option<IsControl> {
        let point = cursor.position_over(layout.bounds())?;
        let inside = content_in(layout)?;
        let mut control = ControlAt { point, found: None };
        let content = self.content.as_widget_mut();
        content.operate_in(&mut tree.children, inside, renderer, &mut control);
        control.found
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Pressable<'_, M> {
    forward_widget!(M, Theme, Renderer; children);

    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Kept>()
    }

    fn state(&self) -> tree::State {
        let shown = match self.is_enabled() {
            true => State::Rest,
            false => State::Disabled,
        };
        tree::State::new(Kept {
            press: Press::default(),
            menu: MenuOpen::default(),
            control: None,
            shown,
            revealed: false,
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
        // What its holder offers is known once the holder is laid out, and
        // the next event asks
        if !self.has_a_use() {
            tree.state.downcast_mut::<Kept>().press.let_go();
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let Self {
            content, align_x, ..
        } = self;
        layout::positioned(
            limits,
            self.width,
            self.height,
            self.padding,
            |limits| {
                let content = content.as_widget_mut();
                content.layout_in(&mut tree.children, renderer, &limits.loose())
            },
            |content, room| content.align(*align_x, Alignment::Center, room),
        )
    }

    /// The button is a stop, then what is in it. One whose menu is open is a
    /// stop though it is disabled: a row of the menu may disable what the menu
    /// hangs from, and the focus comes back to it as the menu closes
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let kept = tree.state.downcast_mut::<Kept>();
        let bounds = layout.bounds();
        operation.custom(Some(&self.id), bounds, &mut kept.menu);
        if !self.passive || self.always_a_stop {
            let stop = self.is_enabled() || self.always_a_stop || kept.menu.0 == Some(true);
            let is = IsControl::that(self.is_enabled());
            kept.press.operate(is, stop, &self.id, bounds, operation);
        }
        let around = match self.passive {
            false => Some(Around::Pressed),
            true => self.can_select().then_some(Around::Chosen),
        };
        if let Some(inside) = content_in(layout) {
            within(around, bounds, operation, |operation| {
                operation.traverse(&mut |operation| {
                    let content = self.content.as_widget_mut();
                    content.operate_in(&mut tree.children, inside, renderer, operation);
                });
            });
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
        // Use what the row had revealed before this event (or focus already in
        // the row), never this event's cursor alone, so a finger tap moving
        // the cursor onto an unseen toggle cannot press it on the same tap.
        let revealed_before =
            self.reveals && (tree.state.downcast_ref::<Kept>().revealed || any_has_focus(tree));
        if let Some(inside) = content_in(layout) {
            let _guard = self.reveals.then(|| RevealGuard::enter(revealed_before));
            self.content.as_widget_mut().update_in(
                &mut tree.children,
                event,
                inside,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        let control = {
            let _guard = self.reveals.then(|| RevealGuard::enter(revealed_before));
            self.control_under(tree, layout, cursor, renderer)
        };
        let is_for_the_control = control.is_some() && Pointer::down(event).is_some();
        let free = !shell.is_event_captured() && !is_for_the_control;
        let kept = tree.state.downcast_mut::<Kept>();
        kept.control = control;
        let heard = (kept.press).hear_with_select(
            event,
            bounds,
            cursor,
            self.can(),
            self.can_select(),
            free,
            &self.id,
        );
        let message = match heard {
            Heard::Began => self.on_down.clone(),
            Heard::Acted => self.message.clone(),
            Heard::Selected(select) => self.on_select.as_ref().map(|f| f(select)),
            Heard::Passed | Heard::Taken => None,
        };
        if let Some(message) = message {
            shell.publish(message);
        }
        if heard != Heard::Passed {
            shell.capture_event();
        }

        let now = self.state_now(kept, cursor.is_over(bounds));
        let new_state = std::mem::replace(&mut kept.shown, now) != now;
        let new_outline = kept.press.outline_changed();
        let hovered_after = match event {
            Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. }) => {
                false
            }
            Event::Touch(_) => tree.state.downcast_ref::<Kept>().revealed,
            _ => cursor.is_over(bounds),
        };
        let revealed_after = self.reveals && (hovered_after || any_has_focus(tree));
        let new_revealed = self.reveals
            && std::mem::replace(
                &mut tree.state.downcast_mut::<Kept>().revealed,
                revealed_after,
            ) != revealed_after;
        // What changed in a frame is drawn in that frame
        if (new_state || new_outline || new_revealed)
            && !matches!(event, Event::Window(window::Event::RedrawRequested(_)))
        {
            frames::redraw(shell, Kind::Change);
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
        // What is in it first, also where the pointer is outside by now: a slider
        // that is held goes on being held
        let content = self.content.as_widget();
        let of_the_content = {
            let revealed = tree.state.downcast_ref::<Kept>().revealed || any_has_focus(tree);
            let _guard = self.reveals.then(|| RevealGuard::enter(revealed));
            content_in(layout).map(|inside| {
                content.mouse_interaction_in(&tree.children, inside, cursor, viewport, renderer)
            })
        };
        if let Some(shape) = of_the_content
            && !matches!(shape, mouse::Interaction::None | mouse::Interaction::Idle)
        {
            return shape;
        }
        // One that is only taken hold of keeps the ordinary pointer, and so does what
        // is over a control that has no shape for it
        let on_a_control = tree.state.downcast_ref::<Kept>().control.is_some();
        if self.can().acts() && !on_a_control && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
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
        let bounds = layout.bounds();
        let Some(visible) = viewport.intersection(&bounds) else {
            return;
        };
        let kept = tree.state.downcast_ref::<Kept>();
        let Kept { press, menu, .. } = kept;
        let own = self.state_now(kept, cursor.is_over(bounds));
        let paint = (self.look)(self.drawn_in(own, menu), theme);
        let radius = paint.corners.into();
        for colour in [paint.background, paint.overlay].into_iter().flatten() {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius,
                        ..Border::default()
                    },
                    snap: true,
                    ..renderer::Quad::default()
                },
                colour,
            );
        }
        if let Some(inside) = content_in(layout) {
            let style = renderer::Style {
                text_color: paint.text.colour(style),
                icon_color: paint.icon.colour(style),
                ..*style
            };
            let content = self.content.as_widget();
            let _guard = self
                .reveals
                .then(|| RevealGuard::enter(kept.revealed || any_has_focus(tree)));
            content.draw_in(
                &tree.children,
                renderer,
                theme,
                &style,
                inside,
                cursor,
                &visible,
            );
        }
        if self.joined {
            return;
        }
        if let Some(Stroke { color, width }) = paint.border {
            // In a layer of its own, which lies over the content's text
            renderer.with_layer(visible, |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color,
                            width,
                            radius,
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    Color::TRANSPARENT,
                );
            });
        }
        if press.outlined() {
            keyboard_target::draw_outline(renderer, bounds, radius, paint.solid(), theme);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let revealed =
            self.reveals && (any_has_focus(tree) || tree.state.downcast_ref::<Kept>().revealed);
        let inside = content_in(layout)?;
        let _guard = self.reveals.then(|| RevealGuard::enter(revealed));
        self.content.as_widget_mut().overlay_in(
            &mut tree.children,
            inside,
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
        use iced_accessibility::accesskit::{
            Action, AriaCurrent, HasPopup, Node, Rect, Role, Toggled,
        };
        use iced_accessibility::{A11yNode, A11yTree};
        let bounds = layout.bounds();
        let mut node = Node::new(match self.said.standing {
            Standing::Heading { .. } => Role::Heading,
            _ if self.passive => Role::ListItem,
            Standing::Shows(_) => Role::ComboBox,
            Standing::OneOf(_) => Role::RadioButton,
            Standing::Ticked(_) => Role::CheckBox,
            Standing::Plain | Standing::Chosen(_) | Standing::Current(_) | Standing::Opens(_) => {
                Role::Button
            }
        });
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        match self.said.standing {
            Standing::Shows(ref value) => {
                node.set_value(value.clone());
                node.set_has_popup(HasPopup::Listbox);
            }
            Standing::Plain => {}
            Standing::Chosen(chosen) if self.passive => node.set_selected(chosen),
            Standing::Chosen(chosen) | Standing::OneOf(chosen) => node.set_toggled(chosen.into()),
            Standing::Ticked(ticks) => node.set_toggled(match ticks {
                Ticks::Off => Toggled::False,
                Ticks::On => Toggled::True,
                Ticks::Some => Toggled::Mixed,
            }),
            Standing::Opens(open) => node.set_expanded(open),
            Standing::Heading { level, open } => {
                node.set_level(level);
                if let Some(open) = open {
                    node.set_expanded(open);
                }
            }
            Standing::Current(true) => node.set_aria_current(AriaCurrent::True),
            Standing::Current(false) => node.set_aria_current(AriaCurrent::False),
        }
        if let Some(open) = tree.state.downcast_ref::<Kept>().menu.0 {
            node.set_expanded(open);
        }
        if self.can().acts() {
            node.add_action(Action::Click);
        }
        if !self.is_enabled() {
            node.set_disabled();
        }
        if let Some(reason) = &self.said.reason {
            node.set_description(reason.clone());
        }
        if self.said.under_way {
            node.set_busy();
        }
        let told = content_in(layout).map_or_else(A11yTree::default, |inside| {
            let content = self.content.as_widget();
            content.a11y_nodes_in(inside, &tree.children, cursor)
        });
        let told = match &self.said.name {
            Some(name) => {
                node.set_label(name.clone());
                without_words(told)
            }
            None => told,
        };
        A11yTree::node_with_child_tree(A11yNode::new(node, self.id.clone()), told)
    }
}

impl<'a, M: Clone + 'a> From<Pressable<'a, M>> for Element<'a, M> {
    fn from(pressable: Pressable<'a, M>) -> Self {
        Element::new(pressable)
    }
}
