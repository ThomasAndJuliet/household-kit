// SPDX-License-Identifier: GPL-3.0-only

//! A dropdown: a trigger showing the selected value, whose list is the
//! window's one menu chain rather than an overlay of its own. Opening it
//! replaces any other open menu, the list's rows can show information (a
//! disabled option says why), and the keyboard moves through it as through
//! any menu: Enter or Space on the trigger opens it with the selected option the
//! keyboard's target, Up and Down move, Enter chooses, Escape closes.
//!
//! [`Dropdown`] is a component of a view: `.into()` makes it a part, its
//! trigger with its list, and the list is known by the part's name. In a view
//! that is not yet the kit's it is made an element
//! ([`Dropdown::element`]), and is given a name there.
//!
//! The trigger asks for a menu ([`menu_control`]) and is itself the source
//! that has it, so it opens its list and nothing round it. The window draws
//! the list ([`MenuPlace::Choices`](crate::window::MenuPlace)): as
//! whole rows, with the selected value in a grey fill and emphasised text,
//! no narrower than the trigger is drawn, the keyboard's target on the selected
//! option. The list's messages are the dropdown's own, `on(i)` for option
//! `i`, so the view it is in must be in the type the window's mount takes
//! ([`WindowUi::mount`](crate::window::WindowUi::mount)).
//!
//! The trigger ([`Face`]) is a control, so it is [`control_height`] tall
//! with its label and caret centred in that, as every control is.
//! It is not the shared [`Button`](crate::button::Button): its paint is the
//! theme's pick-list style at rest and hovered (a field's, not a button
//! look's), which no look draws, and it keeps that. Its sides are
//! `SPACE_XXS` and the `pan-down-symbolic` caret, letter-sized beside the
//! text as a value's own icon is, sits `SPACE_XXXS` from the right edge.
//! Its text is in the `Interface` style of the type scale ([`TextStyle`])
//! and follows the interface size, and its icons with it. The face draws
//! the text itself. It keeps the value's words and nothing of their type:
//! it asks the style for the text and its width, and the control's height,
//! each time it is laid out or drawn, and where its caller gives it no
//! width it asks what its widest choice needs then too. So nothing it
//! measures outlasts a change of the interface size or a font that arrives
//! (a style keeps its widths under what text is set in). A face that is kept across such a
//! change is therefore laid out and drawn as text is set then. A narrow
//! form may give the face less than its height.
//!
//! The open list is not this module's type: its rows are the menu's, in
//! the menu's styles, which follow the interface size as the trigger does.
//! An option that fits the trigger does not always fit a row as wide as
//! the trigger: the chosen option is emphasised in the list, and every row
//! has the icon's column when any option has an icon. So the list is as
//! wide as the trigger or as its own rows need, whichever is more, and the
//! rows say what they need (`MenuSurface::dropdown_rows`).
//! The options a dropdown holds back are behind the menu's own "show the
//! rest" row, so the list is measured with them shown and hidden, and
//! revealing them changes its height and never its width, also when the
//! revealed list has to scroll: such a list counts the scrollbar's column
//! in its width from the start, and its rows have that room until it does.

use crate::menu::{Menu, MenuItem, MenuMark};
use crate::spacing::{SPACE_XXS, SPACE_XXXS, control_height};
use crate::text_style::TextStyle;
use crate::view::{IntoPart, Leaf, Level, Part, Value, leaf};
use crate::window::{AnswersTo, Toggle, declare, menu_control};
use cosmic::Element;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{
    Clipboard, Layout, Shell, Widget, image, layout, mouse, renderer, svg, text,
};
use cosmic::iced::widget::pick_list::{Catalog, Status};
use cosmic::iced::{Event, Length, Rectangle, Size, alignment};
use cosmic::widget::{self, icon};
use cosmic::{Renderer, Theme};
use std::rc::Rc;

/// The style of the closed dropdown's text: the design's for a dropdown.
const TEXT: TextStyle = TextStyle::Interface;

/// The size of the face's two icons, the caret and a choice's own: each is
/// letter-sized beside the face's text
fn icon_size() -> f32 {
    f32::from(TEXT.letter_sized())
}

/// What a dropdown's trigger needs to show any of its choices whole. That
/// is a measurement of text, so it is not a number: it is the choices' words
/// (and which of them has an icon), measured when the width is asked, as
/// text is set then. A dropdown kept while the interface size changes or a
/// font arrives is therefore as wide as its choices need afterwards.
#[derive(Clone, Hash)]
struct Widest(Vec<(String, bool)>);

impl Widest {
    fn now(&self) -> f32 {
        let leading = leading_width();
        choice_width(
            self.0
                .iter()
                .map(|(label, icon)| (label.as_str(), if *icon { leading } else { 0.0 })),
        )
    }
}

/// One option of a dropdown
#[derive(Clone, Debug, PartialEq)]
pub struct DropdownOption {
    pub label: String,
    /// Why it cannot be chosen; the list shows it as the row's information
    pub disabled_reason: Option<String>,
}

/// The width a trigger needs to show any of `labels` whole: the widest, the
/// caret, and the padding
pub fn trigger_width(labels: &[DropdownOption]) -> f32 {
    choice_width(labels.iter().map(|option| (option.label.as_str(), 0.0)))
}

fn choice_width<'a>(choices: impl Iterator<Item = (&'a str, f32)>) -> f32 {
    let (padding, gap) = face_space();
    let text = choices
        .map(|(label, leading_width)| TEXT.width_of(label) + leading_width)
        .fold(0.0, f32::max);
    (text + gap + icon_size() + 2.0 * padding).ceil()
}

/// The face's side room and the gap its caret sits in: `SPACE_XXS` and
/// `SPACE_XXXS` (the Field kind's steps). A control's vertical room is not a
/// padding: the face is [`control_height`] tall and centres its content
fn face_space() -> (f32, f32) {
    (SPACE_XXS, SPACE_XXXS)
}

fn leading_width() -> f32 {
    icon_size() + icon_gap()
}

pub(crate) fn icon_gap() -> f32 {
    SPACE_XXS
}

/// One option as a row of the list: marked where it is the selected one, and
/// with its reason where it cannot be chosen
fn choice_item<M>(choice: Choice, selected: bool, message: M) -> MenuItem<M> {
    MenuItem {
        icon: choice.icon,
        mark: Some(MenuMark::Radio(selected)),
        disabled_reason: choice.option.disabled_reason,
        ..MenuItem::new(choice.option.label, message)
    }
}

/// A dropdown: a value of several, shown on a trigger that opens the list of
/// them.
///
/// In a view it is a component like any other, and takes no name of its own:
/// the part it makes is named by the view, as every part is, and an open list
/// stays with that name ("Menus", `view`). A right press on it is for what is
/// round it: a row's own menu.
///
/// ```
/// use household_widgets::view::{Dropdown, IntoPart, Part};
///
/// #[derive(Clone)]
/// enum Message {
///     Paper(usize),
/// }
///
/// fn paper<'a>(chosen: usize) -> Part<'a, Message> {
///     Dropdown::new(["Plain", "Lined", "Squared"], Some(chosen), Message::Paper).named("paper")
/// }
/// ```
pub struct Dropdown<'a, M> {
    choices: Vec<Choice>,
    reveal: Option<(usize, String)>,
    locked: bool,
    selected: Option<usize>,
    choose: Box<dyn Fn(usize) -> M + 'a>,
}

struct Choice {
    option: DropdownOption,
    icon: Option<icon::Handle>,
}

impl<'a, M> Dropdown<'a, M> {
    /// A dropdown of `labels` showing `selected`, choosing option `i` giving
    /// `on(i)`.
    pub fn new(
        labels: impl IntoIterator<Item = impl AsRef<str>>,
        selected: Option<usize>,
        on: impl Fn(usize) -> M + 'a,
    ) -> Self {
        Self {
            choices: labels
                .into_iter()
                .map(|label| Choice {
                    option: DropdownOption {
                        label: label.as_ref().to_owned(),
                        disabled_reason: None,
                    },
                    icon: None,
                })
                .collect(),
            reveal: None,
            locked: false,
            selected,
            choose: Box::new(on),
        }
    }

    /// The trigger width needed for the widest choice, including its icon
    /// and gap. This includes choices behind the disclosure and is independent
    /// of the current selection and of any width the dropdown is given.
    pub fn preferred_width(&self) -> f32 {
        self.widest().now()
    }

    /// What the trigger needs to show any of the choices
    fn widest(&self) -> Widest {
        Widest(
            self.choices
                .iter()
                .map(|choice| (choice.option.label.clone(), choice.icon.is_some()))
                .collect(),
        )
    }

    /// The list that the dropdown declares to its window: every choice,
    /// those held back ([`Self::reveal_after`]) behind the menu's own "show
    /// the rest" row ([`Row::More`](crate::menu::Row::More)), the last of its
    /// rows.
    pub(crate) fn list(self) -> Menu<M> {
        let reveal = self
            .reveal
            .filter(|(visible_count, _)| *visible_count < self.choices.len());
        let mut visible = Menu::new();
        let mut hidden = Menu::new();
        for (index, choice) in self.choices.into_iter().enumerate() {
            let item = choice_item(choice, self.selected == Some(index), (self.choose)(index));
            if reveal.as_ref().is_some_and(|(count, _)| index >= *count) {
                hidden = hidden.item(item);
            } else {
                visible = visible.item(item);
            }
        }
        match reveal {
            Some((_, label)) => visible.more(label, hidden),
            None => visible,
        }
    }

    /// Option `index` cannot be chosen, for `reason`
    pub fn disabled(mut self, index: usize, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        assert!(!reason.trim().is_empty(), "a disabled option says why");
        if let Some(choice) = self.choices.get_mut(index) {
            choice.option.disabled_reason = Some(reason);
        }
        self
    }

    /// Show an icon with this option, including on the trigger when selected.
    pub fn option_icon(mut self, index: usize, icon: icon::Handle) -> Self {
        if let Some(choice) = self.choices.get_mut(index) {
            choice.icon = Some(icon);
        }
        self
    }

    /// Initially hide the choices after `visible_count` under a disclosure
    /// row. Place the selected choice in the visible group to focus it when
    /// the dropdown opens.
    pub fn reveal_after(mut self, visible_count: usize, label: impl Into<String>) -> Self {
        self.reveal = Some((visible_count, label.into()));
        self
    }

    /// Keep the current choice visible while preventing the list from opening.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

impl<'a, M: Clone + 'static> Dropdown<'a, M> {
    /// The dropdown as a native element, for a view that is not yet the
    /// kit's, as wide as its widest choice needs.
    ///
    /// `name` is the identity in the window of the thing the dropdown chooses
    /// (a setting's name, a form's field), as
    /// [`context_menu`](crate::window::context_menu) says of a source: the
    /// open list stays with it. It is the trigger's identity for the focus
    /// too ([`trigger_id`]).
    pub fn element(self, name: impl Into<String>) -> Element<'a, M> {
        let width = FaceWidth::Choices(self.widest());
        self.element_with(name.into(), width)
    }

    /// [`Self::element`] as wide as `width` says, whatever its choices need
    pub fn element_of_width(
        self,
        name: impl Into<String>,
        width: impl Into<Length>,
    ) -> Element<'a, M> {
        self.element_with(name.into(), FaceWidth::Given(width.into()))
    }

    fn element_with(self, name: String, width: FaceWidth) -> Element<'a, M> {
        let control = self.shown().control(trigger_id(&name), width);
        let (list, opens) = self.opens();
        declare(widget::Id::new(name), Rc::new(list), opens, control)
    }

    /// What its trigger shows
    fn shown(&self) -> Closed {
        let selected = self.selected.and_then(|i| self.choices.get(i));
        Closed {
            label: selected
                .map(|choice| choice.option.label.clone())
                .unwrap_or_default(),
            leading: selected.and_then(|choice| choice.icon.clone()),
            widest: self.widest(),
            opens: !self.locked && !self.choices.is_empty(),
        }
    }

    /// The list, and that the dropdown answers its trigger with it. One that
    /// does not open has the empty list, and is the source of it all the
    /// same, so that what is inside keeps its state as the dropdown is locked
    /// and unlocked.
    fn opens(self) -> (Menu<M>, AnswersTo) {
        let answers = AnswersTo::ItsDropdown {
            selected: self.selected,
        };
        let list = if self.locked {
            Menu::new()
        } else {
            self.list()
        };
        (list, answers)
    }
}

impl<'a, M: Clone + 'static> From<Dropdown<'a, M>> for Part<'a, M> {
    fn from(dropdown: Dropdown<'a, M>) -> Self {
        let closed = dropdown.shown();
        let (list, opens) = dropdown.opens();
        leaf(closed).declaring(list, opens)
    }
}

impl<'a, M: Clone + 'static> IntoPart<'a, M> for Dropdown<'a, M> {
    fn into_part(self) -> Part<'a, M> {
        self.into()
    }
}

/// The closed dropdown as a leaf of a view: what its trigger shows, and what
/// its width follows. The list is no part of the value: nothing of the
/// trigger's size reads it.
#[derive(Value)]
struct Closed {
    label: String,
    leading: Option<icon::Handle>,
    widest: Widest,
    /// A press on it opens the list: it is not locked, and has a choice
    opens: bool,
}

impl Closed {
    /// The trigger, which asks for its list, or for nothing where it does not
    /// open
    fn control<'a, M: Clone + 'a>(&self, id: widget::Id, width: FaceWidth) -> Element<'a, M> {
        let (label, leading) = (self.label.clone(), self.leading.clone());
        if self.opens {
            menu_control(trigger(Face::new(label, leading, width, Some(Toggle)), id))
        } else {
            Element::new(Face::new(label, leading, width, None))
        }
    }
}

impl<'a, M: Clone + 'a> Leaf<'a, M> for Closed {
    fn view(&self, _: Level) -> Element<'a, M> {
        // The toolkit keeps an unnamed widget's identity while it stands
        self.control(widget::Id::unique(), FaceWidth::Box(self.widest.clone()))
    }

    fn asks_for_a_menu(&self) -> bool {
        self.opens
    }
}

/// The focus identity of the trigger of the dropdown that is the element
/// named `name` ([`Dropdown::element`])
pub fn trigger_id(name: &str) -> widget::Id {
    widget::Id::new(format!("{name}:dropdown-trigger"))
}

/// The trigger: the selected value and a caret, publishing a [`Toggle`], a
/// focus target Enter and Space open from
fn trigger<'a>(face: Face, id: widget::Id) -> Element<'a, Toggle> {
    crate::popup::focus_target(id, Element::new(face))
        .on_activate(Toggle)
        .into()
}

/// The closed dropdown: the theme's pick-list paint, as libcosmic draws its
/// own dropdown's trigger, around a text of the kit's type scale
pub struct Face<M = Toggle> {
    /// What assistive technology knows it by
    id: widget::Id,
    /// The value shown: its words. Their type is the style's, asked when
    /// the face is laid out and drawn
    label: String,
    leading: Option<icon::Handle>,
    width: FaceWidth,
    on_press: Option<M>,
}

/// How wide a face is: one of the three
enum FaceWidth {
    /// The length it was given
    Given(Length),
    /// What its dropdown's choices need, whatever its value, which is the
    /// default of a dropdown: asked each time the face is laid out
    Choices(Widest),
    /// The width of the box a view gives it, which is what its choices need
    /// unless the view says otherwise of the part
    Box(Widest),
}

struct FaceParts {
    label: Rectangle,
    leading: Option<Rectangle>,
    caret: Option<Rectangle>,
}

impl<M> Face<M> {
    fn new(
        label: String,
        leading: Option<icon::Handle>,
        width: FaceWidth,
        on_press: Option<M>,
    ) -> Self {
        Self {
            // The toolkit keeps an unnamed widget's identity while it stands
            id: widget::Id::unique(),
            label,
            leading,
            width,
            on_press,
        }
    }

    /// Whether assistive technology asks for the list in `event`
    #[cfg(feature = "a11y")]
    fn is_asked_to_open(&self, event: &Event) -> bool {
        use iced_accessibility::accesskit::Action;
        matches!(event, Event::A11y(id, request)
            if *id == self.id && request.action == Action::Click)
    }

    /// Without the feature the toolkit sends no such event
    #[cfg(not(feature = "a11y"))]
    fn is_asked_to_open(&self, _: &Event) -> bool {
        false
    }

    /// The width the face asks for: its dropdown's choices' as text is set
    /// now, or the one it was given
    fn width(&self) -> Length {
        match &self.width {
            FaceWidth::Given(width) => *width,
            FaceWidth::Choices(choices) => Length::Fixed(choices.now()),
            FaceWidth::Box(_) => Length::Fill,
        }
    }

    /// The room the value's own icon takes before its words: the icon and
    /// its gap, or nothing where the value has no icon
    fn leading_width(&self) -> f32 {
        if self.leading.is_some() {
            leading_width()
        } else {
            0.0
        }
    }

    /// The caret's drawing, at the size it is drawn: asked of the icon
    /// theme when the face is drawn (the theme keeps what it has found), so
    /// the face keeps nothing an icon's size went into
    fn caret() -> Option<svg::Handle> {
        match icon::from_name("pan-down-symbolic")
            .size(TEXT.letter_sized())
            .handle()
            .data
        {
            icon::Data::Svg(handle) => Some(handle),
            icon::Data::Image(_) => None,
        }
    }

    /// The width of the value's words, in the style
    fn label_width(&self) -> f32 {
        TEXT.width_of(&self.label)
    }

    /// The least of a value a face shows before it shows its caret: a
    /// readable beginning and the ellipsis, the same for every value
    fn prefix_width() -> f32 {
        TEXT.width_of("MM…").ceil()
    }

    /// The text as it is drawn in a box of `label`: the value's words in
    /// the style, centred on the box's height, and cut with an ellipsis
    /// where the box is narrower than the text or an icon stands before it
    fn drawn(&self, label: Size) -> text::Text<String, cosmic::iced::Font> {
        let (wrapping, ellipsize) = if self.leading.is_some() || label.width < self.label_width() {
            (
                text::Wrapping::None,
                text::Ellipsize::End(text::EllipsizeHeightLimit::Lines(1)),
            )
        } else {
            (text::Wrapping::default(), text::Ellipsize::default())
        };
        text::Text {
            bounds: label,
            align_x: text::Alignment::Left,
            align_y: alignment::Vertical::Center,
            wrapping,
            ellipsize,
            ..TEXT.plain(self.label.clone())
        }
    }

    fn parts(&self, bounds: Rectangle) -> FaceParts {
        // Reserve a readable prefix and ellipsis before showing the caret.
        // The prefix is the same for every choice.
        let (inset, gap) = face_space();
        let (label_width, prefix_width) = (self.label_width(), Self::prefix_width());
        let icon = icon_size();
        let own_width = self.leading_width();
        let caret_fits = bounds.width >= icon + prefix_width && bounds.height >= icon;
        let (caret_width, edge_gap) = if caret_fits { (icon, gap) } else { (0.0, 0.0) };
        let padding = 2.0 * inset + edge_gap;
        let room = bounds.width - caret_width;
        let leading_fits = self.leading.is_some()
            && bounds.height >= icon
            && room >= own_width + padding + label_width.min(prefix_width);
        let leading_width = if leading_fits { own_width } else { 0.0 };
        let room = room - leading_width;
        // Give a narrow label extra room by reducing all horizontal insets.
        let inset_scale = ((room - label_width) / padding).clamp(0.0, 1.0);
        let start = bounds.x + inset * inset_scale;
        FaceParts {
            label: Rectangle {
                x: start + leading_width,
                y: bounds.center_y(),
                width: (room - padding * inset_scale).max(0.0),
                height: TEXT.line().min(bounds.height),
            },
            leading: leading_fits.then_some(Rectangle {
                x: start,
                y: bounds.center_y() - icon / 2.0,
                width: icon,
                height: icon,
            }),
            caret: caret_fits.then_some(Rectangle {
                x: bounds.x + bounds.width - gap * inset_scale - icon,
                y: bounds.center_y() - icon / 2.0,
                width: icon,
                height: icon,
            }),
        }
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Face<M> {
    fn id(&self) -> Option<widget::Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: widget::Id) {
        self.id = id;
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width(), Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = self.width();
        let text = match width {
            Length::Shrink => self.label_width().round(),
            _ => 0.0,
        };
        let (inset, gap) = face_space();
        let own = match &self.width {
            FaceWidth::Box(choices) => choices.now(),
            _ => text + self.leading_width() + gap + icon_size() + 2.0 * inset,
        };
        let intrinsic = Size::new(own, control_height());
        layout::Node::new(limits.resolve(width, Length::Shrink, intrinsic))
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let is_pressed = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) && cursor.is_over(layout.bounds());
        if let Some(message) = &self.on_press
            && (is_pressed || self.is_asked_to_open(event))
        {
            shell.publish(message.clone());
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use cosmic::iced::advanced::Renderer as _;
        use cosmic::iced::advanced::image::Renderer as _;
        use cosmic::iced::advanced::svg::Renderer as _;
        use cosmic::iced::advanced::text::Renderer as _;
        let bounds = layout.bounds();
        let locked = self.on_press.is_none();
        let status = if !locked && cursor.is_over(bounds) {
            Status::Hovered
        } else {
            Status::Active
        };
        let style = Catalog::style(theme, &(), status);
        let color = if locked {
            theme
                .cosmic()
                .background(theme.transparent)
                .component
                .on_disabled
                .into()
        } else {
            style.text_color
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: style.border,
                shadow: cosmic::iced::Shadow::default(),
                snap: true,
            },
            style.background,
        );
        let FaceParts {
            label,
            leading,
            caret,
        } = self.parts(bounds);
        if let (Some(handle), Some(at)) = (Self::caret(), caret) {
            renderer.draw_svg(svg::Svg::new(handle).color(color), at, at);
        }
        if let (Some(icon), Some(at)) = (&self.leading, leading) {
            let opacity: f32 = if locked { 0.5 } else { 1.0 };
            match &icon.data {
                icon::Data::Svg(handle) => {
                    let svg = svg::Svg::new(handle.clone());
                    let svg = if icon.symbolic {
                        svg.color(color)
                    } else {
                        svg.opacity(opacity)
                    };
                    renderer.draw_svg(svg, at, at);
                }
                icon::Data::Image(handle) => {
                    renderer.draw_image(image::Image::new(handle.clone()).opacity(opacity), at, at);
                }
            }
        }
        if label.width <= 0.0 || label.height <= 0.0 {
            return;
        }
        renderer.fill_text(self.drawn(label.size()), label.position(), color, *viewport);
    }

    /// A box that opens a list, and the value it shows. What it is called
    /// stands beside it, and the view says it (`view::IntoPart::called`)
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        _tree: &Tree,
        _cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Action, HasPopup, Node, Rect, Role};
        let bounds = layout.bounds();
        let mut node = Node::new(Role::ComboBox);
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        node.set_value(self.label.clone());
        node.set_has_popup(HasPopup::Listbox);
        if self.on_press.is_some() {
            node.add_action(Action::Click);
        } else {
            node.set_disabled();
        }
        iced_accessibility::A11yTree::leaf(node, self.id.clone())
    }
}

#[cfg(test)]
#[path = "dropdown_tests.rs"]
mod tests;
