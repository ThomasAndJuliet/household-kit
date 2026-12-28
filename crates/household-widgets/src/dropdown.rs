// SPDX-License-Identifier: GPL-3.0-only

//! A dropdown: a trigger showing the selected value, whose list is the
//! window's one menu chain rather than an overlay of its own. Opening it
//! replaces any other open menu, the list's rows can show information (a
//! disabled option says why), and the keyboard moves through it as through
//! any menu: Enter or Space on the trigger opens it with the selected option the
//! keyboard's target, Up and Down move, Enter chooses, Escape closes.
//!
//! The trigger is a [`menu_button`](crate::window::menu_button); the app's
//! window adapter builds the list's panels from [`DropdownMenu::rendered`],
//! as whole rows with the selected value in a grey fill and
//! emphasised text, no narrower than the trigger ([`DropdownMenu::width`],
//! given to [`MenuSurface::dropdown_rows`](crate::menu_surface::MenuSurface::dropdown_rows)),
//! with the session's disclosures, the keyboard's target the selected option ([`DropdownMenu::selected`]).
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
//! rows say what they need
//! ([`MenuSurface::dropdown_rows`](crate::menu_surface::MenuSurface::dropdown_rows)).
//! The options a dropdown holds back are behind the menu's own "show the
//! rest" row, so the list is measured with them shown and hidden, and
//! revealing them changes its height and never its width, also when the
//! revealed list has to scroll: such a list counts the scrollbar's column
//! in its width from the start, and its rows have that room until it does.

use crate::menu::{Menu, MenuItem, MenuMark};
use crate::spacing::{SPACE_XXS, SPACE_XXXS, control_height};
use crate::text_style::TextStyle;
use crate::window::{Declaration, Declared, Toggle, UiEvent, menu_button};
use cosmic::Element;
use cosmic::iced::advanced::widget::Tree;
use cosmic::iced::advanced::{
    Clipboard, Layout, Shell, Widget, image, layout, mouse, renderer, svg, text,
};
use cosmic::iced::widget::pick_list::{Catalog, Status};
use cosmic::iced::{Event, Length, Rectangle, Size, alignment};
use cosmic::widget::{self, icon};
use cosmic::{Renderer, Theme};
use std::marker::PhantomData;
use std::rc::Rc;

/// The style of the closed dropdown's text: the design's for a dropdown.
const TEXT: TextStyle = TextStyle::Interface;

/// The size of the face's two icons, the caret and a choice's own: each is
/// letter-sized beside the face's text
fn icon_size() -> f32 {
    f32::from(TEXT.letter_sized())
}

/// What a dropdown declares to its window: the list as a menu, and the
/// width of its trigger, which the list is no narrower than.
#[derive(Clone)]
pub struct DropdownMenu<M> {
    /// The list: every choice, with those a dropdown holds back
    /// ([`Dropdown::reveal_after`]) behind the menu's own "show the rest"
    /// row ([`Row::More`](crate::menu::Row::More)), the last of its rows. Use [`Self::rendered`]
    /// for the menu a window draws.
    pub menu: Menu<M>,
    /// How wide the trigger is: asked when it is wanted ([`Self::width`])
    width: TriggerWidth,
    /// The selected option, which the keyboard's target starts on
    pub selected: Option<usize>,
}

/// How wide a dropdown's trigger is: the width its application gave it, or
/// what it needs to show any of its choices whole. The second is a
/// measurement of text, so it is not a number: it is the choices' words
/// (and which of them has an icon), measured when the width is asked, as
/// text is set then. A dropdown kept while the interface size changes or a
/// font arrives is therefore as wide as its choices need afterwards.
///
/// Not right yet: a dropdown given a length that is not fixed (one that
/// fills its row) declares what its choices need, since what the trigger
/// is given is not known where the list is declared, so its list can be
/// narrower than its trigger. That goes when the kit builds a dropdown's
/// list itself, from the trigger's box.
#[derive(Clone, Debug)]
enum TriggerWidth {
    Given(f32),
    Widest(Rc<[(String, bool)]>),
}

impl TriggerWidth {
    fn now(&self) -> f32 {
        match self {
            Self::Given(width) => *width,
            Self::Widest(choices) => {
                let leading = leading_width();
                choice_width(
                    choices
                        .iter()
                        .map(|(label, icon)| (label.as_str(), if *icon { leading } else { 0.0 })),
                )
            }
        }
    }
}

impl<M> DropdownMenu<M> {
    /// The width of the trigger, which the list is no narrower than
    /// ([`MenuSurface::dropdown_rows`](crate::menu_surface::MenuSurface::dropdown_rows)):
    /// measured now, where it is the choices' own
    pub fn width(&self) -> f32 {
        self.width.now()
    }
}

impl<M: Clone> DropdownMenu<M> {
    /// The list as a window draws it: the same menu, its messages the
    /// application's. Its "show the rest" row is the menu's own, so the
    /// surface that draws it is given the session's disclosures as every
    /// menu with such a row is
    /// ([`MenuSurface::disclosures`](crate::menu_surface::MenuSurface::disclosures)),
    /// and revealing the rest changes the list's height and never its
    /// width.
    pub fn rendered<R: 'static, X>(&self, lift: impl Fn(M) -> X) -> Menu<UiEvent<R, X>> {
        self.menu
            .clone()
            .map(|message| UiEvent::Application(lift(message)))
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

/// The list as a menu: every option a row, the selected one marked, a
/// disabled one with its reason, and choosing option `i` giving `on(i)`
pub fn dropdown_menu<M>(
    options: &[DropdownOption],
    selected: Option<usize>,
    on: impl Fn(usize) -> M,
) -> DropdownMenu<M> {
    let mut menu = Menu::new();
    for (i, option) in options.iter().enumerate() {
        menu = menu.item(choice_item(
            option.clone(),
            None,
            selected == Some(i),
            on(i),
        ));
    }
    DropdownMenu {
        menu,
        width: TriggerWidth::Widest(
            options
                .iter()
                .map(|option| (option.label.clone(), false))
                .collect(),
        ),
        selected,
    }
}

fn choice_item<M>(
    option: DropdownOption,
    icon: Option<icon::Handle>,
    selected: bool,
    message: M,
) -> MenuItem<M> {
    MenuItem {
        label: option.label,
        message,
        icon,
        shortcut: None,
        mark: Some(MenuMark::Radio(selected)),
        disabled_reason: option.disabled_reason,
        destructive: false,
        detail: None,
    }
}

/// A dropdown being made; turn it into an element with `.into()`. `R` is the
/// app's root type, and `T` its declaration of a dropdown's list.
pub struct Dropdown<'a, M, R, T> {
    choices: Vec<Choice>,
    reveal: Option<(usize, String)>,
    locked: bool,
    selected: Option<usize>,
    choose: Box<dyn Fn(usize) -> M + 'a>,
    width: Option<Length>,
    name: Option<String>,
    _kinds: PhantomData<fn() -> (R, T)>,
}

struct Choice {
    option: DropdownOption,
    icon: Option<icon::Handle>,
}

/// A dropdown of `labels` showing `selected`, choosing option `i` giving `on(i)`
pub fn dropdown<'a, M, R, T>(
    labels: impl IntoIterator<Item = impl AsRef<str>>,
    selected: Option<usize>,
    on: impl Fn(usize) -> M + 'a,
) -> Dropdown<'a, M, R, T> {
    Dropdown {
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
        width: None,
        name: None,
        _kinds: PhantomData,
    }
}

impl<'a, M, R, T> Dropdown<'a, M, R, T> {
    /// The trigger width needed for the widest choice, including its icon
    /// and gap. This includes choices behind the disclosure and is independent
    /// of the current selection and any [`Self::width`] override.
    pub fn preferred_width(&self) -> f32 {
        TriggerWidth::Widest(
            self.choices
                .iter()
                .map(|choice| (choice.option.label.clone(), choice.icon.is_some()))
                .collect(),
        )
        .now()
    }

    /// The trigger's width, where not its options'
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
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

    /// The dropdown's name, which makes its identity in its window and its
    /// trigger's, for focus ([`trigger_id`]), where its place in the view
    /// is not enough
    pub fn id(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

impl<'a, M, R, T> From<Dropdown<'a, M, R, T>> for Element<'a, M>
where
    M: Clone + 'a,
    R: From<Declared> + Clone + 'static,
    T: Declaration + From<DropdownMenu<M>>,
{
    fn from(dropdown: Dropdown<'a, M, R, T>) -> Self {
        // The trigger's width: the application's, or what the choices need,
        // which is measured when the trigger is laid out and when the list
        // asks, and not here
        let preferred = match dropdown.width {
            Some(Length::Fixed(fixed)) => TriggerWidth::Given(fixed),
            _ => TriggerWidth::Widest(
                dropdown
                    .choices
                    .iter()
                    .map(|choice| (choice.option.label.clone(), choice.icon.is_some()))
                    .collect(),
            ),
        };
        let Dropdown {
            choices,
            reveal,
            locked,
            selected,
            choose,
            width,
            name,
            ..
        } = dropdown;
        let shown = selected.and_then(|i| choices.get(i));
        let label = shown
            .map(|choice| choice.option.label.clone())
            .unwrap_or_default();
        let leading = shown.and_then(|choice| choice.icon.clone());
        let width = match width {
            Some(width) => FaceWidth::Given(width),
            None => FaceWidth::Choices(preferred.clone()),
        };
        if locked {
            return Element::new(Face::new(label, leading, width, None));
        }
        let face = Face::new(label, leading, width, Some(Toggle));

        let reveal = reveal.filter(|(visible_count, _)| *visible_count < choices.len());
        let mut visible = Menu::new();
        let mut hidden = Menu::new();
        for (index, Choice { option, icon }) in choices.into_iter().enumerate() {
            let item = choice_item(option, icon, selected == Some(index), choose(index));
            if reveal.as_ref().is_some_and(|(count, _)| index >= *count) {
                hidden = hidden.item(item);
            } else {
                visible = visible.item(item);
            }
        }
        let menu = match reveal {
            Some((_, label)) => visible.more(label, hidden),
            None => visible,
        };
        let declared = DropdownMenu {
            menu,
            width: preferred,
            selected,
        };
        let source = name.clone().map(widget::Id::new);
        let button = name.as_deref().map(trigger_id);
        menu_button::<M, R, T>(source, T::from(declared), trigger(face, button))
    }
}

/// The focus identity of the trigger of the dropdown named `name`
pub fn trigger_id(name: &str) -> widget::Id {
    widget::Id::new(format!("{name}:dropdown-trigger"))
}

/// The trigger: the selected value and a caret, publishing a [`Toggle`], a
/// focus target Enter and Space open from
fn trigger<'a>(face: Face, id: Option<widget::Id>) -> Element<'a, Toggle> {
    let id = id.unwrap_or_else(widget::Id::unique);
    crate::popup::focus_target(id, Element::new(face))
        .on_activate(Toggle)
        .into()
}

/// The closed dropdown: the theme's pick-list paint, as libcosmic draws its
/// own dropdown's trigger, around a text of the kit's type scale
pub struct Face<M = Toggle> {
    /// The value shown: its words. Their type is the style's, asked when
    /// the face is laid out and drawn
    label: String,
    leading: Option<icon::Handle>,
    width: FaceWidth,
    on_press: Option<M>,
}

/// How wide a face is: one of the two, never both
enum FaceWidth {
    /// The length it was given
    Given(Length),
    /// What its dropdown's choices need, whatever its value, which is the
    /// default of a dropdown: asked each time the face is laid out
    Choices(TriggerWidth),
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
            label,
            leading,
            width,
            on_press,
        }
    }

    /// The width the face asks for: its dropdown's choices' as text is set
    /// now, or the one it was given
    fn width(&self) -> Length {
        match &self.width {
            FaceWidth::Given(width) => *width,
            FaceWidth::Choices(choices) => Length::Fixed(choices.now()),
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
        let intrinsic = Size::new(
            text + self.leading_width() + gap + icon_size() + 2.0 * inset,
            control_height(),
        );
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
        if let Some(message) = &self.on_press
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            )
            && cursor.is_over(layout.bounds())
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
}

#[cfg(test)]
#[path = "dropdown_tests.rs"]
mod tests;
