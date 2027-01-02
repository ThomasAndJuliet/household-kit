// SPDX-License-Identifier: GPL-3.0-only

//! The household's one button. Buttons differ in how they look and hardly in
//! what they do, so they share their code (21 Nov 2026): every button look,
//! Primary, Secondary, Tertiary, Destructive and Icon, is this one [`Button`];
//! a look changes only its paint and its side inset. How a button is pressed,
//! and what it draws round its content, is `pressable.rs`', which the
//! navigation entry is made of too.
//!
//! # What every button shares
//!
//! - **Height:** a control's ([`control_height`]: the line of the
//!   interface's text and 12, so 32 at the default interface size). The
//!   content is centred in it, so nothing below sets a vertical padding. A
//!   row that lines buttons up with something else asks that function
//!   rather than counting pixels. Toggles are not buttons: they are
//!   [`toggle_height`](crate::spacing::toggle_height) tall
//!   ([`crate::segmented_control`], the switch).
//! - **Width:** its content plus its look's side inset on each side
//!   ([`ButtonLook::inset`]), *measured in its largest state*. A button's size
//!   never depends on its state, so nothing beside it moves as the pointer
//!   comes and goes (21 Nov): hover, press, focus, selection and the disabled
//!   fade only repaint, and a label that changes with the button's own state
//!   (Copy, then Copied) is given to [`Button::other_labels`], so the button is
//!   laid out as wide as its widest label whichever one it shows. A *value*
//!   shown as the label (which model is chosen) is not a state: a new value is
//!   a new button. [`Button::width`] gives a fixed or filling width instead,
//!   the content centred in it.
//! - **The compact form** ([`Button::compact`]; rule 48, a responsive
//!   component owns its compact form): a control-high square showing only the
//!   leading icon or element, centred, with no side inset, so a mark up to
//!   the square's size (rule 10's 20 px identity marks) is drawn whole. The
//!   label stays its accessible name. The Icon look is always this square.
//! - **Hover and pressed washes** drawn inside the button's own box, with
//!   its pill corners (rule 25d: "very rounded for buttons"; libcosmic's
//!   `radius_xl`).
//! - **The disabled fade** (rule 6): with no message the button is disabled
//!   and its colours are mixed towards the page.
//! - **The keyboard-target outline**, drawn on the button's own edge, inside
//!   it (rule 6a; see [Borders](#borders)).
//! - **Its tooltip** ([`Button::tooltip`]; the Icon look cannot be built
//!   without one, rule 4) and its accessible name (the label).
//!
//! # What a look changes
//!
//! | look | paint | side inset |
//! |---|---|---|
//! | Primary | accent fill, on-accent semibold label | `SPACE_S` |
//! | Secondary | 2 px accent border drawn inside, accent semibold label | `SPACE_S` |
//! | Tertiary | accent semibold underlined label, a wash on hover and press | `SPACE_S` |
//! | Destructive | Primary's, in the theme's destructive colours | `SPACE_S` |
//! | TertiaryDestructive | Tertiary's, in a failure's tone (`meaning.rs`) | `SPACE_S` |
//! | Icon | libcosmic's icon button; the muted accent while selected (on) | none: always the square |
//! | Plain | the Icon look's paint, a regular body-text-colour label (not accent, not underlined) | `SPACE_S` |
//!
//! A label's type is a style of the type scale
//! ([`TextStyle`](crate::view::TextStyle)): `InterfaceEmphasised` for every
//! look but Plain, whose label is a readable part of a line and is
//! `Interface`. A look adds colour, and Tertiary its underline, to the
//! style; it changes neither the size nor the weight.
//!
//! Every labelled look can be chosen ([`Button::selected`]): the muted
//! accent fill and its on colours, the size unchanged.
//!
//! # Measuring, and a label that does not fit
//!
//! A button's width is whole pixels, and a parent asks it
//! ([`Button::natural_width`], [`width_of`]) rather than estimating: the
//! answer is the very measurement layout makes. The natural width is the
//! full label's; only a parent giving *less* room cuts the label, which then
//! ends in an ellipsis and, for a button with no tooltip of its own, is given
//! whole in a tooltip, while it is cut and only then (rules 14-16).
//!
//! Every size above is a step of the kit's one scale ([`crate::spacing`]),
//! never a pixel count written here. The fixed
//! sizes left are not layout: a caller's 20 px identity mark is an icon's
//! role (rule 10), and the label's size and line are its style's, which
//! follow the interface size, as the action icon beside it does
//! (letter-sized: 16 at 14).
//!
//! # Borders
//!
//! A border is part of its box (21 Nov 2026), as iced has it, which makes its
//! measurements predictable. A button draws every border it has, Secondary's
//! and the keyboard-target outline, *inside its own edge*, over its fill, and
//! none of them takes layout room: a button is the same size at rest, hovered,
//! pressed, focused and disabled, and whatever the width of its border. Nothing
//! is drawn outside the box. The side inset is measured from the box's outer
//! edge and is at least [`ButtonLook::thickest_border`], so a border that
//! thickens with state never meets the content.
//!
//! The keyboard's focus is the household's keyboard-target outline
//! ([`crate::keyboard_target`], rule 6a), the same for every look, and the
//! same code that draws a navigation entry's: a 1 px dark-grey stroke on
//! the button's own edge, and on a solid fill dark enough for it to be
//! indistinct (Primary, Destructive, a chosen Icon) a white stroke just
//! inside it, nearest the fill. It is resolved against the fill actually
//! shown, not the look.
//!
//! # Example
//!
//! ```
//! use household_widgets::button::{Button, ButtonLook};
//!
//! // Every size is a step of the scale, and every labelled look has the
//! // same box: the side inset is `SPACE_S` (16 px) for each
//! assert_eq!(ButtonLook::Primary.inset(), 16.0);
//! assert_eq!(ButtonLook::Tertiary.inset(), 16.0);
//! assert_eq!(ButtonLook::Icon.inset(), 0.0);
//!
//! // A Copy button that says Copied for a moment is as wide as "Copied"
//! // in both states; an app picks the look and nothing else
//! #[derive(Clone)]
//! enum Message { Copy }
//! let copy: cosmic::Element<'_, Message> = Button::secondary("Copy")
//!     .other_labels(["Copied"])
//!     .on_press(Message::Copy)
//!     .into();
//! # let _ = copy;
//! ```

use cosmic::iced::advanced::layout;
use cosmic::iced::advanced::renderer;
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, mouse, overlay};
use cosmic::iced::widget::text::Wrapping;
use cosmic::iced::{Alignment, Background, Color, Event, Length, Padding, Rectangle, Size, Vector};
use cosmic::widget;
use cosmic::widget::tooltip::Position;
use cosmic::{Element, Renderer, Theme, theme};
use household_tones::{Meaning, Srgb};

use crate::forward::InChild;
use crate::look::srgb;
pub use crate::pressable::{Ink, Paint, State, Stroke};
use crate::pressable::{Pressable, Said, ShownAs, Standing};
use crate::spacing::{SPACE_S, SPACE_XXS, control_height};
use crate::surface::Corners;
use crate::text_style::TextStyle;
use crate::tooltip::{Tip, tooltip_when_cut, tooltip_with};
use std::cell::Cell;
use std::rc::Rc;

/// An action icon's size (rule 10): letter-sized beside the label of its
/// button, in the style a label of `look` is in, so 16 at an interface
/// size of 14 and 2 more than the text at every size. An icon button's is
/// the same, as its icon is an action's with the label left out.
pub(crate) fn action_icon(look: ButtonLook) -> u16 {
    label_style(look).letter_sized()
}
/// Secondary's border, drawn inside its box (15 Oct)
pub(crate) const SECONDARY_BORDER: f32 = 2.0;

/// The corner radii of part `n` of `count` buttons joined in a row (top
/// left, top right, bottom right, bottom left): `radius` where the part is
/// an end of the row, square where it touches a neighbour
pub fn part_corners(n: usize, count: usize, radius: [f32; 4]) -> [f32; 4] {
    let [top_left, top_right, bottom_right, bottom_left] = radius;
    let first = n == 0;
    let last = n + 1 >= count;
    [
        if first { top_left } else { 0.0 },
        if last { top_right } else { 0.0 },
        if last { bottom_right } else { 0.0 },
        if first { bottom_left } else { 0.0 },
    ]
}

/// What a button looks like: its paint and its side inset (see the
/// module's table). Everything else is the one [`Button`]'s
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ButtonLook {
    /// The one main action of a view or dialog (rule 7)
    Primary,
    /// The other actions beside it
    Secondary,
    /// Low-weight actions (Learn more, Reset to default)
    Tertiary,
    /// What cannot be undone, and stop: Primary's shape in the theme's
    /// destructive colours
    Destructive,
    /// A rare destructive action kept out of the way: Tertiary in the
    /// tone of a failure
    TertiaryDestructive,
    /// An icon alone (rule 4), its name in its tooltip
    Icon,
    /// The Icon look's paint (no fill at rest, the icon button's hover and
    /// pressed washes, the muted accent while selected) with a label in the
    /// body text colour: regular weight, not accent, not underlined. For a
    /// control that is a plain readable part of a line and still a button:
    /// an activity strip's icon and "×4" count, each opening its list. The
    /// same box as every labelled look
    Plain,
}

impl ButtonLook {
    /// The space at each side of a labelled button's content: `SPACE_S`
    /// for every labelled look, so the same content makes the same box
    /// whatever the look, and only the paint differs (21 Nov 2026).
    /// None for Icon, which is always the square
    pub fn inset(self) -> f32 {
        match self {
            Self::Icon => 0.0,
            Self::Primary
            | Self::Secondary
            | Self::Destructive
            | Self::Plain
            | Self::Tertiary
            | Self::TertiaryDestructive => SPACE_S,
        }
    }

    /// Whether a button of this look has a fill or a border at rest
    fn has_a_box(self) -> bool {
        match self {
            Self::Primary | Self::Secondary | Self::Destructive => true,
            Self::Plain | Self::Tertiary | Self::TertiaryDestructive | Self::Icon => false,
        }
    }

    /// How far a button's box reaches past what is seen of it: past its content
    /// where the look has neither a fill nor a border at rest, and nowhere where
    /// it has. `alone` is whether its content is its icon in the square, which
    /// `square` is the side of.
    ///
    /// What is seen of an icon is its picture, all of it, with the room that the
    /// drawing in it leaves at its edges: that differs from icon to icon.
    pub(crate) fn seen_within(self, alone: bool, square: f32) -> crate::view::SeenWithin {
        let inset = if self.has_a_box() {
            0.0
        } else if alone {
            (square - f32::from(action_icon(self))) / 2.0
        } else {
            self.inset()
        };
        crate::view::SeenWithin::sides(inset, inset)
    }

    /// The thickest border this look ever draws, in any state: Secondary's
    /// 2 px, or the keyboard-target outline's two strokes (1 px dark, 1 px
    /// white) on a solid fill. The look's inset is at least this, so no
    /// state's border meets the content, and none of them is added to the
    /// button's size
    pub fn thickest_border(self) -> f32 {
        SECONDARY_BORDER
    }

    fn tertiary(self) -> bool {
        matches!(self, Self::Tertiary | Self::TertiaryDestructive)
    }

    /// The looks that are drawn with the icon button's washes
    fn washed(self) -> bool {
        matches!(self, Self::Icon | Self::Plain)
    }

    pub(crate) fn filled(self) -> bool {
        matches!(self, Self::Primary | Self::Destructive)
    }
}

/// A filled look's colours where the app knows them better than the theme
/// it is drawn in: libcosmic draws every window in the theme of the window
/// in front, so a window behind others gives its Send button its own faded
/// accent here ([`Button::fill_colours`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FillColours {
    /// The fill at rest
    pub base: Color,
    pub hovered: Color,
    pub pressed: Color,
    /// The label and icons on the fill
    pub on: Color,
}

/// The corners of every button's box, whatever its look
pub(crate) const CORNERS: Corners = Corners::Round;

/// The paint of `look` in `state`, `selected` (an Icon's toggle that is
/// on), with `fill` replacing a filled look's theme colours. Its corners are
/// the pill's, for every look, washes too (rule 25d). For the Icon look
/// unselected this is libcosmic's own icon button, whose colours are read
/// back from its theme
pub fn paint(
    look: ButtonLook,
    selected: bool,
    fill: Option<FillColours>,
    state: State,
    theme: &Theme,
) -> Paint {
    let cosmic = theme.cosmic();
    let page = crate::look::page(theme);
    if selected {
        // Chosen, on any look (rule 6: toggles and chosen parts in the muted
        // accent). Secondary keeps its border, so a chosen chip is still
        // the outlined pill it was
        let mut chosen = muted_paint(state, theme);
        if look == ButtonLook::Secondary {
            chosen.border = paint(look, false, None, state, theme).border;
        }
        return chosen;
    }
    if look.washed() {
        let style = icon_style(state, theme);
        let colour = |background: Option<Background>| match background {
            Some(Background::Color(colour)) => Some(colour),
            _ => None,
        };
        return Paint {
            background: colour(style.background),
            overlay: colour(style.overlay),
            text: style.text_color.map_or(Ink::HolderWords, Ink::Colour),
            icon: style.icon_color.map_or(Ink::HolderIcons, Ink::Colour),
            border: None,
            corners: CORNERS.radius(theme),
        };
    }
    if look.filled() {
        let component = if look == ButtonLook::Destructive {
            &cosmic.destructive_button
        } else {
            &cosmic.accent_button
        };
        let fill = fill.unwrap_or_else(|| FillColours {
            base: component.base.into(),
            hovered: component.hover.into(),
            pressed: component.pressed.into(),
            // The on colour through the fill rule against the fill at
            // rest, greys going to that same on colour (rule 6), so
            // COSMIC's own is kept
            on: on_fill_on(component.on.into(), component.base.into()),
        });
        let background = match state {
            State::Rest => fill.base,
            State::Hovered => fill.hovered,
            State::Pressed => fill.pressed,
            State::Disabled => fade(fill.base, page),
        };
        // Disabled: on the faded fill, its own on colour, dimmed (rule 6,
        // "What is drawn on a fill")
        let text = match state {
            State::Disabled => on_disabled_fill(background),
            _ => fill.on,
        };
        return Paint {
            background: Some(background),
            overlay: None,
            text: Ink::Colour(text),
            icon: Ink::Colour(text),
            border: None,
            corners: CORNERS.radius(theme),
        };
    }
    // Secondary and the Tertiary looks: no fill, COSMIC's button washes
    let background = match state {
        State::Hovered => Some(cosmic.icon_button.hover.into()),
        State::Pressed => Some(cosmic.icon_button.pressed.into()),
        State::Rest | State::Disabled => None,
    };
    let colour: Color = if look == ButtonLook::TertiaryDestructive {
        crate::meaning::tones(Meaning::Failure, page, theme).text
    } else {
        cosmic.accent_text_color().into()
    };
    let text = match state {
        State::Disabled => fade(colour, page),
        _ => colour,
    };
    Paint {
        background,
        overlay: None,
        text: Ink::Colour(text),
        icon: Ink::Colour(text),
        border: (look == ButtonLook::Secondary).then_some(Stroke {
            color: text,
            width: SECONDARY_BORDER,
        }),
        corners: CORNERS.radius(theme),
    }
}

/// A toggle that is on (rule 6): the muted accent, COSMIC's washes laid
/// over it when hovered and pressed, so they come out darker (rule 6a);
/// disabled, the fill faded with its own on colour dimmed
fn muted_paint(state: State, theme: &Theme) -> Paint {
    let cosmic = theme.cosmic();
    let (muted, on) = crate::muted_colours(theme);
    let (fill, wash, on) = match state {
        State::Rest => (muted, None, on),
        State::Hovered => (muted, Some(cosmic.icon_button.hover.into()), on),
        State::Pressed => (muted, Some(cosmic.icon_button.pressed.into()), on),
        State::Disabled => {
            let fill = fade(muted, crate::look::page(theme));
            (fill, None, on_disabled_fill(fill))
        }
    };
    Paint {
        background: Some(fill),
        overlay: wash,
        text: Ink::Colour(on),
        icon: Ink::Colour(on),
        border: None,
        corners: CORNERS.radius(theme),
    }
}

/// libcosmic's icon button in `state`; disabled, its icon faded, as the
/// Icon class draws a disabled icon as strongly as an enabled one
fn icon_style(state: State, theme: &Theme) -> widget::button::Style {
    use cosmic::widget::button::Catalog;
    let class = theme::Button::Icon;
    match state {
        State::Rest => theme.active(false, false, &class),
        State::Hovered => theme.hovered(false, false, &class),
        State::Pressed => theme.pressed(false, false, &class),
        State::Disabled => {
            let colour = crate::look::disabled_text(theme);
            widget::button::Style {
                icon_color: Some(colour),
                text_color: Some(colour),
                ..widget::button::Style::new()
            }
        }
    }
}

/// libcosmic's own button `class` with its focus ring left off. libcosmic
/// draws focus as a 1 px accent line round the button, *outside* it, which
/// breaks the border rule (module documentation); a widget that draws the
/// household's keyboard-target outline itself (a menu row's contour) uses this
/// so that nothing else is drawn
pub(crate) fn unringed(class: theme::Button) -> theme::Button {
    use cosmic::widget::button::Catalog;
    let class = std::rc::Rc::new(class);
    theme::Button::Custom {
        active: Box::new({
            let class = class.clone();
            move |_, theme| theme.active(false, false, &class)
        }),
        disabled: Box::new({
            let class = class.clone();
            move |theme| theme.disabled(&class)
        }),
        hovered: Box::new({
            let class = class.clone();
            move |_, theme| theme.hovered(false, false, &class)
        }),
        pressed: Box::new(move |_, theme| theme.pressed(false, false, &class)),
    }
}

/// The Tertiary look's wash and label colour in `state`, for a Tertiary
/// drawn by another widget: the menu's More row ([`crate::menu_parts::tertiary_row_paint`])
pub(crate) fn tertiary_paint(state: State, theme: &Theme) -> Paint {
    paint(ButtonLook::Tertiary, false, None, state, theme)
}

/// A colour mixed toward the ground, for what cannot act now; mixed
/// rather than made translucent, as a symbolic icon's colour loses its
/// alpha in some renderers
pub(crate) fn fade(on: Color, ground: Color) -> Color {
    let mix = |a: f32, b: f32| b + (a - b) * 0.4;
    Color::from_rgb(
        mix(on.r, ground.r),
        mix(on.g, ground.g),
        mix(on.b, ground.b),
    )
}

fn with_alpha(c: Srgb, a: f32) -> Color {
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a,
    }
}

/// `on` on `fill` through the fill rule (rule 6), greys going to `on`
fn on_fill_on(on: Color, fill: Color) -> Color {
    with_alpha(
        household_tones::on_fill(srgb(on), srgb(fill), srgb(on)),
        on.a,
    )
}

/// A disabled item on the faded `fill` (rule 6): the faded fill's own on
/// colour, dimmed towards it
pub(crate) fn on_disabled_fill(fill: Color) -> Color {
    let on = household_tones::on_muted(srgb(fill));
    with_alpha(household_tones::dimmed_over(on, srgb(fill)), fill.a)
}

/// The household's one button (see the module's documentation). Pick a
/// look with a constructor, then say what it does
pub struct Button<'a, M> {
    look: ButtonLook,
    label: String,
    /// What assistive technology calls it, where that is more than the label
    called: Option<String>,
    other_labels: Vec<String>,
    content: Option<Element<'a, M>>,
    other_contents: Vec<Element<'a, M>>,
    leading: Option<Element<'a, M>>,
    trailing: Option<widget::icon::Handle>,
    compact: bool,
    /// Whether it is chosen, where it was told
    selected: Option<bool>,
    /// Whether what it shows and hides is there, where it was told
    opens: Option<bool>,
    /// Why it cannot be pressed, where the caller said it for assistive
    /// technology (`Button::reason`)
    reason: Option<String>,
    /// What it does is being done now (`Button::under_way`)
    under_way: bool,
    on_press: Option<M>,
    offered: Option<Box<dyn Fn() -> bool + 'a>>,
    id: Option<widget::Id>,
    width: Length,
    start: bool,
    tip: Option<(Tip<'a, M>, Position)>,
    fill: Option<FillColours>,
    corners: Option<[f32; 4]>,
    joined: bool,
    shown: Option<ShownAs<'a>>,
}

impl<'a, M: Clone + 'a> Button<'a, M> {
    /// A button of `look` labelled `label`. The label is also its
    /// accessible name, in the compact form too
    pub fn new(look: ButtonLook, label: impl Into<String>) -> Self {
        Self {
            look,
            label: label.into(),
            called: None,
            other_labels: Vec::new(),
            content: None,
            other_contents: Vec::new(),
            leading: None,
            trailing: None,
            compact: false,
            selected: None,
            opens: None,
            reason: None,
            under_way: false,
            on_press: None,
            offered: None,
            id: None,
            width: Length::Shrink,
            start: false,
            tip: None,
            fill: None,
            corners: None,
            joined: false,
            shown: None,
        }
    }

    /// A button of `look` whose content is `content`, an element of the
    /// caller's (a chip's name over its caption, a row's cells), in place of
    /// a label; `name` is its accessible name. It is the same box as every
    /// button: a control high, its look's side inset, the content centred,
    /// as wide as the content is, whole pixels. It is never cut with an
    /// ellipsis (the caller's content is the caller's to fit; give a
    /// [`Button::width`] and a content that fits it). A content that changes
    /// with the button's own state is given its other forms in
    /// [`Button::other_contents`]
    pub fn with_content(
        look: ButtonLook,
        content: Element<'a, M>,
        name: impl Into<String>,
    ) -> Self {
        let mut button = Self::new(look, name);
        button.content = Some(content);
        button
    }

    /// The other contents a [`Button::with_content`] button shows in its own
    /// states: it is laid out as wide as the widest, as
    /// [`Button::other_labels`] does for labels
    pub fn other_contents(mut self, contents: impl IntoIterator<Item = Element<'a, M>>) -> Self {
        self.other_contents = contents.into_iter().collect();
        self
    }

    pub fn primary(label: impl Into<String>) -> Self {
        Self::new(ButtonLook::Primary, label)
    }

    pub fn secondary(label: impl Into<String>) -> Self {
        Self::new(ButtonLook::Secondary, label)
    }

    pub fn tertiary(label: impl Into<String>) -> Self {
        Self::new(ButtonLook::Tertiary, label)
    }

    pub fn destructive(label: impl Into<String>) -> Self {
        Self::new(ButtonLook::Destructive, label)
    }

    pub fn tertiary_destructive(label: impl Into<String>) -> Self {
        Self::new(ButtonLook::TertiaryDestructive, label)
    }

    /// An icon button (rule 4): `icon` at the action icon's size in the
    /// control-high square, named `name` for assistive technology, and the
    /// tooltip it cannot be built without, below it unless moved
    /// ([`Button::tooltip`])
    pub fn icon(icon: widget::icon::Icon, name: impl Into<String>, tip: Tip<'a, M>) -> Self {
        Self::icon_with(icon.size(action_icon(ButtonLook::Icon)).into(), name, tip)
    }

    /// [`Button::icon`] showing an element of the caller's, centred in the
    /// square: a 20 px identity mark (rule 10), a recoloured icon
    pub fn icon_with(content: Element<'a, M>, name: impl Into<String>, tip: Tip<'a, M>) -> Self {
        let mut button = Self::new(ButtonLook::Icon, name);
        button.leading = Some(content);
        button.tip = Some((tip, Position::Bottom));
        button
    }

    /// What a press does. Without it the button is disabled (faded)
    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    pub fn on_press_maybe(mut self, message: Option<M>) -> Self {
        self.on_press = message;
        self
    }

    /// The button is disabled while `offered` says no, which is asked at each
    /// event and each frame: for a holder that knows only by its layout
    /// whether there is anything to press the button for
    /// ([`crate::tab_strip`]'s overflow buttons)
    pub(crate) fn offered_while(mut self, offered: impl Fn() -> bool + 'a) -> Self {
        self.offered = Some(Box::new(offered));
        self
    }

    /// A stable identity for focus navigation and for a menu it opens
    pub fn id(mut self, id: widget::Id) -> Self {
        self.id = Some(id);
        self
    }

    /// An action icon before the label
    pub fn leading_icon(self, icon: impl Into<widget::icon::Handle>) -> Self {
        let size = action_icon(self.look);
        self.leading(widget::icon::icon(icon.into()).size(size).into())
    }

    /// An element of the caller's before the label (a mark), shown alone
    /// in the compact form
    pub fn leading(mut self, element: Element<'a, M>) -> Self {
        self.leading = Some(element);
        self
    }

    /// An action icon after the label; the compact form leaves it out
    pub fn trailing_icon(mut self, icon: impl Into<widget::icon::Handle>) -> Self {
        self.trailing = Some(icon.into());
        self
    }

    /// The other labels this button shows in its own states (Copy, then
    /// Copied): it is laid out as wide as the widest, whichever it shows,
    /// so its size never changes with its state. A shorter one is in the middle
    /// of that width, or at its start where the look has no box at rest
    pub fn other_labels<S: Into<String>>(mut self, labels: impl IntoIterator<Item = S>) -> Self {
        self.other_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// The compact form: the control-high square with the leading icon or
    /// element centred in it and no side inset, the label kept as the
    /// accessible name. A mark up to the square's size is drawn whole. One
    /// larger is a design error: layout gives it the square, and what it draws
    /// beyond that is drawn outside the button (`button_tests::clipped` finds
    /// one in a test). With nothing leading there is nothing to show alone,
    /// and the button stays labelled
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// The corner radii (top left, top right, bottom right, bottom left)
    /// in place of the pill's, so a parent joining buttons can square the
    /// corners that touch a neighbour ([`part_corners`]; the split
    /// button's parts are joined so)
    pub fn corners(mut self, radii: [f32; 4]) -> Self {
        self.corners = Some(radii);
        self
    }

    /// The button is one of boxes joined with no gap, and its parent draws
    /// every border of it: one round the group, the lines between the boxes,
    /// and over them the keyboard's outline ([`crate::spacing`], Borders; it
    /// is [`crate::split_button`]'s). Fill, washes and label colours are the
    /// look's as ever
    pub(crate) fn joined(mut self, joined: bool) -> Self {
        self.joined = joined;
        self
    }

    /// The state the button is drawn in, as
    /// [`Pressable::shown_as`](crate::pressable::Pressable::shown_as) has it:
    /// the action part of [`crate::split_button`] is lit with its menu part
    pub(crate) fn shown_as(mut self, shown: impl Fn(State, bool) -> State + 'a) -> Self {
        self.shown = Some(Box::new(shown));
        self
    }

    /// Whether the button is chosen (rule 6): a toggle that is on, a
    /// button whose menu or panel is open, a chosen chip or row. It is drawn in the muted accent with
    /// its on colours, on every look (Secondary keeps its 2 px border); the
    /// button's size does not change. For a chosen option of a list or a
    /// question use Secondary (a chip with a border) or Plain (a row or a
    /// strip part with no border at rest).
    ///
    /// Told either way, the button is a toggle to assistive technology, on or
    /// off; so a button that is never chosen is not told
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// The button shows and hides something of the page, which is there while it
    /// is `open`. Assistive technology is told; the look does not change
    pub(crate) fn opens(mut self, open: bool) -> Self {
        self.opens = Some(open);
        self
    }

    /// What assistive technology calls it, in place of the label: the label and
    /// what its icon marks
    pub(crate) fn called(mut self, name: String) -> Self {
        self.called = Some(name);
        self
    }

    /// Why it cannot be pressed, for assistive technology alone: what shows the
    /// button shows the reason
    pub(crate) fn reason(mut self, reason: Option<String>) -> Self {
        self.reason = reason;
        self
    }

    /// What it does is being done now: the busy mark stands in the room of its
    /// leading element, or of its label where it has none, and the button is as
    /// large as it was. Assistive technology is told that it is busy. Whether it can
    /// be pressed meanwhile is the caller's to say
    pub(crate) fn under_way(mut self, under_way: bool) -> Self {
        self.under_way = under_way;
        self
    }

    /// A fixed or filling width, the content centred in it, in place of
    /// the content's own. What is centred is as wide as the widest of the labels
    /// ([`Button::other_labels`]): a shorter one in a look without a box begins
    /// where that does
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Start the content at the inset instead of centring it in a wider
    /// box ([`Button::width`]). For buttons of one width stacked in a form,
    /// whose icons and labels stand in columns: centring each one's content
    /// in the shared width would put each icon at its own x. Has no effect
    /// on a button as wide as its content
    pub fn content_start(mut self, start: bool) -> Self {
        self.start = start;
        self
    }

    /// The button's tooltip, on `position`'s side
    pub fn tooltip(mut self, tip: Tip<'a, M>, position: Position) -> Self {
        self.tip = Some((tip, position));
        self
    }

    /// Move the tooltip to `position`'s side
    pub fn tooltip_position(mut self, position: Position) -> Self {
        if let Some((_, at)) = self.tip.as_mut() {
            *at = position;
        }
        self
    }

    /// A filled look's colours from the app (see [`FillColours`]); `None`
    /// keeps the theme's
    pub fn fill_colours(mut self, fill: Option<FillColours>) -> Self {
        self.fill = fill;
        self
    }

    /// The width this button is laid out at with room to spare: its content
    /// (the label and its [`Button::other_labels`], in its look's style, the
    /// leading element and the trailing icon, with the row's spacing) plus its
    /// look's side inset on each side, in whole pixels. A parent that wants to
    /// know how much room the button needs asks this before layout and does
    /// not estimate (rule 48); it is the very measurement layout makes, so the
    /// two are equal (`button_tests` checks every look). The leading element
    /// is measured in place, hence `&mut self`
    ///
    /// ```
    /// use household_widgets::button::{Button, width_of, ButtonLook};
    /// # fn main() {
    /// # let renderer = household_widgets::button::headless_renderer().expect("native renderer");
    /// let mut button = Button::<()>::tertiary("Set up in Settings");
    /// let wide = button.natural_width(&renderer);
    /// assert_eq!(wide.fract(), 0.0);
    /// assert_eq!(wide, width_of(&renderer, ButtonLook::Tertiary, &["Set up in Settings"], None, false));
    /// # }
    /// ```
    pub fn natural_width(&mut self, renderer: &Renderer) -> f32 {
        let square = control_height();
        if self.is_compact() {
            return square;
        }
        let leading = self.leading.as_mut().map(|element| {
            let mut tree = Tree::new(element.as_widget());
            element
                .as_widget_mut()
                .layout(&mut tree, renderer, &unbounded())
                .size()
                .width
        });
        let mut forms = self.forms(false);
        let widest = natural(&mut forms, renderer).width;
        row_width(self.look, leading, widest, self.trailing.is_some()) + 2.0 * self.look.inset()
    }

    /// Whether the button is the compact square
    fn is_compact(&self) -> bool {
        (self.compact || self.look == ButtonLook::Icon) && self.leading.is_some()
    }

    /// Every form of the content the button must have room for: the label
    /// (in its look's style) and its other labels, or the caller's
    /// content and its other contents. `cut` makes labels the ellipsizing
    /// kind a parent's narrow room cuts
    fn forms(&mut self, cut: bool) -> Vec<Element<'a, M>> {
        if let Some(content) = self.content.take() {
            let mut forms = vec![content];
            forms.append(&mut self.other_contents);
            return forms;
        }
        label_forms(self.look, cut, &self.label, &self.other_labels)
    }

    /// The button, its given tooltip, and, for a label that a narrow room may
    /// cut, the flag layout sets when it did cut it, with the tip that then
    /// says the label whole
    #[allow(clippy::type_complexity)]
    pub(crate) fn assemble(
        mut self,
    ) -> (
        Element<'a, M>,
        Option<(Tip<'a, M>, Position)>,
        Option<(Rc<Cell<bool>>, Tip<'a, M>)>,
    ) {
        let square = control_height();
        let is_compact = self.is_compact();
        let (content, cut) = self.content();
        let (content, width, inset) = match (is_compact, self.width) {
            // The square in the middle of the width that it fills
            (true, Length::Fill) => {
                let content = widget::container(content).center_x(square);
                (content.into(), Length::Fill, 0.0)
            }
            (true, _) => (content, Length::Fixed(square), 0.0),
            (false, width) => (content, width, self.look.inset()),
        };
        let look = self.look;
        let chosen = self.selected.unwrap_or(false);
        let (fill, corners) = (self.fill, self.corners);
        let drawn = move |state: State, theme: &Theme| {
            let mut paint = paint(look, chosen, fill, state, theme);
            if let Some(corners) = corners {
                paint.corners = corners;
            }
            paint
        };
        let standing = match (self.opens, self.selected) {
            (Some(open), _) => Standing::Opens(open),
            (None, Some(selected)) => Standing::Chosen(selected),
            (None, None) => Standing::Plain,
        };
        let mut button = Pressable::new(content, drawn)
            .padding(Padding::from([0.0, inset]))
            .width(width)
            .height(Length::Fixed(square))
            .align_x(if self.start {
                Alignment::Start
            } else {
                Alignment::Center
            })
            .on_press_maybe(self.on_press)
            .joined(self.joined)
            .said(Said {
                name: Some(self.called.unwrap_or(self.label)),
                standing,
                reason: self.reason,
                under_way: self.under_way,
            });
        if let Some(offered) = self.offered {
            button = button.offered_while(offered);
        }
        if let Some(shown) = self.shown {
            button = button.shown_as(shown);
        }
        if let Some(id) = self.id {
            button = button.id(id);
        }
        (button.into(), self.tip, cut)
    }

    /// What stands inside the button's inset, taken out of it: in the compact
    /// form the leading element alone, else the leading element, the label or
    /// the caller's content, and the trailing icon in a row. With it, for a
    /// label that may be cut, the flag and the tip of [`Button::assemble`]
    #[allow(clippy::type_complexity)]
    fn content(&mut self) -> (Element<'a, M>, Option<(Rc<Cell<bool>>, Tip<'a, M>)>) {
        let look = self.look;
        let busy = || Element::from(crate::busy::spinner(label_style(look)));
        let mark_for_label = self.under_way && self.leading.is_none();
        if self.under_way {
            // In the room of all that stood there, a count beside the icon too
            self.leading = self.leading.take().map(|leading| {
                Element::new(Widest {
                    labels: vec![busy(), leading],
                    stands: Alignment::Center,
                    has_a_cut: false,
                    reserve: 0.0,
                    is_cut: Rc::default(),
                })
            });
        }
        if self.is_compact()
            && let Some(leading) = self.leading.take()
        {
            return (leading, None);
        }
        let mut parts: Vec<Element<'a, M>> = Vec::with_capacity(3);
        parts.extend(self.leading.take());
        // An icon alone (a part with no label): no label to
        // make a gap for, so the icon is all the content
        let icon_only = self.content.is_none() && self.label.is_empty() && !parts.is_empty();
        let labelled = self.content.is_none() && !icon_only;
        let shown = labelled.then(|| match mark_for_label {
            // In the middle of what room there is
            true => widget::container(busy()).center_x(Length::Fill).into(),
            false => label(look, true, self.label.clone()),
        });
        let is_cut = Rc::new(Cell::new(false));
        let cut = labelled.then(|| (is_cut.clone(), Tip::text(self.label.clone())));
        // The row has already set aside the gap before the icon, so only
        // the icon's own width is kept
        let reserve = if self.trailing.is_some() {
            f32::from(action_icon(look))
        } else {
            0.0
        };
        if !icon_only {
            let mut labels = self.forms(false);
            if mark_for_label {
                labels.insert(0, busy());
            }
            let has_a_cut = shown.is_some();
            labels.extend(shown);
            // A word without a box round it is in line with what is above it,
            // whichever of its words it is. The busy mark is no word
            let stands = if look.has_a_box() || mark_for_label {
                Alignment::Center
            } else {
                Alignment::Start
            };
            parts.push(Element::new(Widest {
                labels,
                stands,
                has_a_cut,
                reserve,
                is_cut,
            }));
        }
        parts.extend(
            self.trailing
                .take()
                .map(|icon| widget::icon::icon(icon).size(action_icon(look)).into()),
        );
        let content = Element::new(Whole {
            content: widget::row::with_children(parts)
                .spacing(SPACE_XXS)
                .align_y(Alignment::Center)
                .into(),
        });
        (content, cut)
    }
}

impl<'a, M: Clone + 'a> From<Button<'a, M>> for Element<'a, M> {
    /// The button with its tooltip. A button with no tooltip of its own
    /// whose label a parent's room cuts short ends the label in an ellipsis
    /// and gives it whole in a tooltip, and only then (rules 14-16)
    fn from(button: Button<'a, M>) -> Self {
        let (button, tip, cut) = button.assemble();
        match (tip, cut) {
            (Some((tip, position)), _) => tooltip_with(button, tip, position),
            (None, Some((flag, whole))) => tooltip_when_cut(button, whole, Position::Bottom, flag),
            (None, None) => button,
        }
    }
}

/// The width of a button of `look` with room to spare, from what it holds:
/// the `labels` (the label and its [`Button::other_labels`]), the width of a
/// leading element if any, and whether it has a trailing icon, in whole
/// pixels. This is [`Button::natural_width`] for a button an app has not
/// built yet; a [`Button`] with a leading element measures it in place
pub fn width_of(
    renderer: &Renderer,
    look: ButtonLook,
    labels: &[&str],
    leading: Option<f32>,
    trailing_icon: bool,
) -> f32 {
    if look == ButtonLook::Icon && leading.is_some() {
        return control_height();
    }
    let (first, others) = labels.split_first().map_or(("", &[][..]), |(f, o)| (*f, o));
    let others: Vec<String> = others.iter().map(|s| (*s).to_string()).collect();
    let mut forms: Vec<Element<'_, ()>> = label_forms(look, false, first, &others);
    let widest = natural(&mut forms, renderer).width;
    row_width(look, leading, widest, trailing_icon) + 2.0 * look.inset()
}

/// [`width_of`] for a view, which decides layout without a `Renderer`: the
/// text is measured in the style [`label`] draws it in
/// ([`label_style`]), the widest of `labels` (the label and its
/// [`Button::other_labels`]) kept. The
/// answer is whole pixels and equals [`Button::natural_width`] (`button_tests`
/// checks every look). `leading` is the width of a leading element, if any
pub fn label_width(
    look: ButtonLook,
    labels: &[&str],
    leading: Option<f32>,
    trailing_icon: bool,
) -> f32 {
    if look == ButtonLook::Icon && leading.is_some() {
        return control_height();
    }
    row_width(look, leading, text_width(look, labels), trailing_icon) + 2.0 * look.inset()
}

/// The widest of `labels` as `look` draws them, unrounded
pub(crate) fn text_width(look: ButtonLook, labels: &[&str]) -> f32 {
    let style = label_style(look);
    labels
        .iter()
        .map(|text| style.width_of(text))
        .fold(0.0, f32::max)
}

/// The style a label of `look` is in: `InterfaceEmphasised`, which the
/// design gives to buttons, for every look but Plain; Plain's label is a
/// readable part of a line and not an action's name in a box, and is
/// `Interface`
fn label_style(look: ButtonLook) -> TextStyle {
    if look == ButtonLook::Plain {
        TextStyle::Interface
    } else {
        TextStyle::InterfaceEmphasised
    }
}

/// A headless renderer, for a doctest or an app's test to measure with;
/// `None` where the native tiny-skia renderer cannot be made. It does not pin
/// fonts: this crate's own tests build theirs with `test_fonts::renderer`
#[doc(hidden)]
pub fn headless_renderer() -> Option<Renderer> {
    use cosmic::iced::advanced::renderer::Headless;
    cosmic::iced::futures::executor::block_on(<Renderer as Headless>::new(
        cosmic::iced::Font::default(),
        cosmic::iced::Pixels(14.0),
        Some("tiny-skia"),
    ))
}

/// The content row's width in whole pixels: its parts and the spacing
/// between them, as the row lays them out, then rounded up
fn row_width(look: ButtonLook, leading: Option<f32>, widest: f32, trailing: bool) -> f32 {
    // No label: an icon alone has no gap for one
    let mut parts: Vec<f32> = if widest > 0.0 || leading.is_none() {
        vec![widest.ceil()]
    } else {
        Vec::new()
    };
    parts.extend(leading);
    if trailing {
        parts.push(f32::from(action_icon(look)));
    }
    let gaps = parts.len().saturating_sub(1) as f32;
    (parts.iter().sum::<f32>() + gaps * SPACE_XXS).ceil()
}

fn unbounded() -> layout::Limits {
    layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY))
}

/// The largest size of `forms` laid out with all the room they want
fn natural<M>(forms: &mut [Element<'_, M>], renderer: &Renderer) -> Size {
    forms.iter_mut().fold(Size::ZERO, |most, form| {
        let mut tree = Tree::new(form.as_widget());
        let size = form
            .as_widget_mut()
            .layout(&mut tree, renderer, &unbounded())
            .size();
        Size::new(most.width.max(size.width), most.height.max(size.height))
    })
}

/// The forms of a label to measure: the label and `others`, each in the
/// style `look` draws it in
fn label_forms<'a, M: 'a>(
    look: ButtonLook,
    cut: bool,
    text: &str,
    others: &[String],
) -> Vec<Element<'a, M>> {
    std::iter::once(text.to_string())
        .chain(others.iter().cloned())
        .map(|text| label(look, cut, text))
        .collect()
}

/// A label of `look`, in its style ([`label_style`]), on one line. Tertiary's
/// is underlined ([`Underlined`]). Where `cut`, the label ends in an ellipsis if
/// the room it is given is too little for it
fn label<'a, M: 'a>(look: ButtonLook, cut: bool, text: String) -> Element<'a, M> {
    use cosmic::iced::advanced::text::{Ellipsize, EllipsizeHeightLimit};
    let style = label_style(look);
    let mut text = style.text(text).wrapping(Wrapping::None);
    if cut {
        text = text.ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
    }
    if look.tertiary() {
        let content = text.into();
        Element::new(Underlined { content, style })
    } else {
        text.into()
    }
}

/// A label on one line with a line under it, as wide as the words that are drawn:
/// in a label that is cut it ends with the ellipsis.
///
/// The toolkit can say an underline of a span of a text and not of a text, and
/// it never cuts a text in spans with an ellipsis. So the label is a text like
/// any other button's, and its line is drawn here, where the toolkit draws a
/// span's (`rich.rs`): a pixel high, and above the text's baseline as reckoned
/// there by 0.08 of its size.
struct Underlined<'a, M> {
    content: Element<'a, M>,
    style: TextStyle,
}

impl<M> Widget<M, Theme, Renderer> for Underlined<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, layout, operate, a11y_nodes);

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
        let size = self.style.size();
        let baseline = size + (self.style.line() - size) / 2.0;
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    y: bounds.y + baseline - size * 0.08,
                    height: 1.0,
                    ..bounds
                },
                snap: true,
                ..renderer::Quad::default()
            },
            style.text_color,
        );
        let content = self.content.as_widget();
        content.draw_in(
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

/// The content rounded up to whole pixels: its width is the next whole
/// pixel, so a button's width is whole whatever its content measures
struct Whole<'a, M> {
    content: Element<'a, M>,
}

impl<M> Widget<M, Theme, Renderer> for Whole<'_, M> {
    forward_widget!(M, Theme, Renderer; children, diff, size, operate, update, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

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
        let size = node.size();
        layout::Node::with_children(
            Size::new(size.width.ceil(), size.height),
            node.children().to_vec(),
        )
    }
}

/// The first of `labels`, laid out in the room of the largest of them
/// all, where it `stands` from side to side: how a button is as wide in every state. Only
/// the first is drawn, hears events (a busy mark turns by them) and is seen by
/// operations; the others are measured.
///
/// Given less room than the largest wants, and a cut form, the last of `labels`
/// where it `has_a_cut` (the label filling its room, ending in an ellipsis), which
/// is not measured with them, it takes all the room and draws
/// that form instead, saying so in `is_cut`; a button's natural width stays
/// the full label's, and only a parent giving less cuts it. `reserve` is room
/// the row keeps after it (a trailing icon)
struct Widest<'a, M> {
    labels: Vec<Element<'a, M>>,
    stands: Alignment,
    has_a_cut: bool,
    reserve: f32,
    is_cut: Rc<Cell<bool>>,
}

impl<M> Widest<'_, M> {
    /// How many of the labels are measured: all but the cut form
    fn measured(&self) -> usize {
        self.labels.len() - usize::from(self.has_a_cut)
    }

    /// The place among the labels of the one that is shown
    fn shown(&self) -> usize {
        if self.is_cut.get() {
            self.measured()
        } else {
            0
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Widest<'_, M> {
    fn children(&self) -> Vec<Tree> {
        self.labels.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(self.labels.as_mut_slice());
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let n = self.measured();
        let open = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, limits.max().height));
        let mut nodes = self
            .labels
            .iter_mut()
            .take(n)
            .zip(tree.children.iter_mut())
            .map(|(label, tree)| label.as_widget_mut().layout(tree, renderer, &open));
        let Some(shown) = nodes.next() else {
            return layout::Node::new(Size::ZERO);
        };
        let size = nodes.fold(shown.size(), |most, node| {
            Size::new(
                most.width.max(node.size().width),
                most.height.max(node.size().height),
            )
        });
        let size = Size::new(size.width.ceil(), size.height);
        let room = limits.max().width - self.reserve;
        // Past the measured ones there is the cut form or nothing
        if let (Some(cut), true) = (
            self.labels.get_mut(n),
            size.width > room + 0.01 && room.is_finite(),
        ) && let Some(cut_tree) = tree.children.get_mut(n)
        {
            let room = room.max(0.0);
            let fitted = cut.as_widget_mut().layout(
                cut_tree,
                renderer,
                &layout::Limits::new(Size::ZERO, Size::new(room, limits.max().height)),
            );
            self.is_cut.set(true);
            let whole = Size::new(room, size.height);
            return layout::Node::with_children(
                whole,
                vec![fitted.align(Alignment::Start, Alignment::Center, whole)],
            );
        }
        self.is_cut.set(false);
        let shown = shown.align(self.stands, Alignment::Center, size);
        layout::Node::with_children(size, vec![shown])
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
        let Some(layout) = layout.children().next() else {
            return;
        };
        let shown = self.shown();
        if let Some((label, state)) = self.labels.get(shown).zip(tree.children.get(shown)) {
            label
                .as_widget()
                .draw(state, renderer, theme, style, layout, cursor, viewport);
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
        let shown = self.shown();
        if let (Some(shown), Some(state), Some(layout)) = (
            self.labels.get_mut(shown),
            tree.children.get_mut(shown),
            layout.children().next(),
        ) {
            let shown = shown.as_widget_mut();
            shown.update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let (Some(label), Some(state), Some(layout)) = (
            self.labels.first_mut(),
            tree.children.first_mut(),
            layout.children().next(),
        ) {
            label
                .as_widget_mut()
                .operate(state, layout, renderer, operation);
        }
    }
}

#[cfg(test)]
#[path = "button_look_tests.rs"]
mod look_tests;
#[cfg(test)]
#[path = "button_tests.rs"]
mod tests;
