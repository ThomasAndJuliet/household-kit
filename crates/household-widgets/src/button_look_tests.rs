// SPDX-License-Identifier: GPL-3.0-only

//! Every look of a button and of a navigation entry in every state, against
//! libcosmic's button wearing the classes the kit gave it, pixel by pixel.
//!
//! libcosmic's button lives on here alone, as the reference: the kit's
//! buttons are to look as that button did in them.
//! [`old`] is the paint they had, as it was, so that a colour changed in
//! `button::paint` or `navigation_style::paint` is seen here.

use super::*;
use crate::navigation_style::{NavigationButton, Prominence};
use crate::test_renderer::renderer;
use crate::text_style::tests::WithInterfaceSize;
use crate::view::InterfaceSize;
use cosmic::iced::Point;
use cosmic::iced::advanced::clipboard;
use cosmic::iced::advanced::renderer::{Headless, Style};
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::runtime::user_interface::{Cache, UserInterface};

/// The kit's buttons as they were painted through libcosmic
mod old {
    use super::super::{ButtonLook, FillColours, fade, icon_style, on_disabled_fill, on_fill_on};
    use super::super::{SECONDARY_BORDER, State};
    use crate::navigation_style::Prominence;
    use cosmic::iced::{Background, Color, Vector};
    use cosmic::widget::button;
    use cosmic::{Theme, theme};

    /// What a button's look drew in one state
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Paint {
        /// The fill inside the button's box: a filled look's fill, or a wash
        background: Option<Color>,
        /// A wash laid over the fill (a selected Icon's hover and press)
        overlay: Option<Color>,
        /// The label's and icons' colour; `None` leaves libcosmic's
        text: Option<Color>,
        /// A border drawn inside the box (Secondary's)
        border: Option<Color>,
    }

    /// The paint of `look` in `state`, `selected` (an Icon's toggle that is
    /// on), with `fill` replacing a filled look's theme colours. For the Icon
    /// look unselected this is libcosmic's own icon button, read back from
    /// its theme
    fn paint(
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
                chosen.border = Some(unselected_border(state, theme));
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
                text: style.icon_color,
                border: None,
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
                text: Some(text),
                border: None,
            };
        }
        // Secondary and the Tertiary looks: no fill, COSMIC's button washes
        let background = match state {
            State::Hovered => Some(cosmic.icon_button.hover.into()),
            State::Pressed => Some(cosmic.icon_button.pressed.into()),
            State::Rest | State::Disabled => None,
        };
        let colour: Color = if look == ButtonLook::TertiaryDestructive {
            cosmic.destructive_text_color().into()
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
            text: Some(text),
            border: (look == ButtonLook::Secondary).then_some(text),
        }
    }

    /// Secondary's border colour in `state`
    fn unselected_border(state: State, theme: &Theme) -> Color {
        paint(ButtonLook::Secondary, false, None, state, theme)
            .border
            .unwrap_or(Color::TRANSPARENT)
    }

    /// A toggle that is on (rule 6): the muted accent, COSMIC's washes laid
    /// over it when hovered and pressed, so they come out darker (rule 6a);
    /// disabled, the fill faded with its own on colour dimmed
    fn muted_paint(state: State, theme: &Theme) -> Paint {
        let cosmic = theme.cosmic();
        let (muted, on) = crate::muted_colours(theme);
        match state {
            State::Disabled => {
                let fill = fade(muted, crate::look::page(theme));
                Paint {
                    background: Some(fill),
                    overlay: None,
                    text: Some(on_disabled_fill(fill)),
                    border: None,
                }
            }
            _ => Paint {
                background: Some(muted),
                overlay: match state {
                    State::Hovered => Some(cosmic.icon_button.hover.into()),
                    State::Pressed => Some(cosmic.icon_button.pressed.into()),
                    _ => None,
                },
                text: Some(on),
                border: None,
            },
        }
    }

    /// The libcosmic style of `look` in `state`
    pub(super) fn style(
        look: ButtonLook,
        selected: bool,
        fill: Option<FillColours>,
        state: State,
        corners: Option<[f32; 4]>,
        joined: bool,
        theme: &Theme,
    ) -> button::Style {
        let radius: [f32; 4] = corners.unwrap_or_else(|| theme.cosmic().corner_radii.radius_xl);
        if look.washed() && !selected {
            let mut style = icon_style(state, theme);
            style.border_radius = radius.into();
            style
        } else {
            let paint = paint(look, selected, fill, state, theme);
            button::Style {
                shadow_offset: Vector::default(),
                background: paint.background.map(Background::Color),
                overlay: paint.overlay.map(Background::Color),
                // Pills, every look, washes too (rule 25d); a joined part (a split
                // button's) is a pill only at the row's ends
                border_radius: radius.into(),
                border_width: if paint.border.is_some() && !joined {
                    SECONDARY_BORDER
                } else {
                    0.0
                },
                border_color: paint
                    .border
                    .filter(|_| !joined)
                    .unwrap_or(Color::TRANSPARENT),
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: paint.text,
                text_color: paint.text,
            }
        }
    }

    /// The libcosmic class drawing `look`
    pub(super) fn class(
        look: ButtonLook,
        selected: bool,
        fill: Option<FillColours>,
        corners: Option<[f32; 4]>,
        joined: bool,
        shown: Option<State>,
    ) -> theme::Button {
        theme::Button::Custom {
            active: Box::new(move |_, theme| {
                style(
                    look,
                    selected,
                    fill,
                    shown.unwrap_or(State::Rest),
                    corners,
                    joined,
                    theme,
                )
            }),
            disabled: Box::new(move |theme| {
                style(
                    look,
                    selected,
                    fill,
                    State::Disabled,
                    corners,
                    joined,
                    theme,
                )
            }),
            hovered: Box::new(move |_, theme| {
                style(
                    look,
                    selected,
                    fill,
                    shown.unwrap_or(State::Hovered),
                    corners,
                    joined,
                    theme,
                )
            }),
            pressed: Box::new(move |_, theme| {
                style(
                    look,
                    selected,
                    fill,
                    shown.unwrap_or(State::Pressed),
                    corners,
                    joined,
                    theme,
                )
            }),
        }
    }

    /// The class of a navigation entry
    pub(super) fn navigation_class(prominence: Prominence, current: bool) -> theme::Button {
        let style = move |state: State, theme: &Theme| {
            let c = theme.cosmic();
            let hovered = matches!(state, State::Hovered | State::Pressed);
            let disabled = matches!(state, State::Disabled);
            let mut wash: Color = c.palette.neutral_5.into();
            wash.a = if hovered { 0.30 } else { 0.20 };
            let (mut fill, on) = crate::muted_colours(theme);
            if disabled {
                fill.a *= 0.5;
                wash.a *= 0.5;
            }
            let prominent = prominence == Prominence::Prominent && current;
            let ink: Color = if prominent {
                on
            } else if current {
                c.accent_text_color().into()
            } else {
                c.on_bg_color().into()
            };
            let mut ink = ink;
            if disabled {
                ink.a *= 0.5;
            }
            button::Style {
                shadow_offset: Vector::default(),
                background: if prominent {
                    Some(Background::Color(fill))
                } else if current || hovered {
                    Some(Background::Color(wash))
                } else {
                    None
                },
                overlay: if prominent && hovered {
                    Some(Background::Color(wash))
                } else {
                    None
                },
                border_radius: c.corner_radii.radius_s.into(),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                outline_width: 0.0,
                outline_color: Color::TRANSPARENT,
                icon_color: Some(ink),
                text_color: Some(ink),
            }
        };
        theme::Button::Custom {
            active: Box::new(move |_, t| style(State::Rest, t)),
            hovered: Box::new(move |_, t| style(State::Hovered, t)),
            pressed: Box::new(move |_, t| style(State::Pressed, t)),
            disabled: Box::new(move |t| style(State::Disabled, t)),
        }
    }
}

const SIZE: Size = Size::new(240.0, 48.0);
/// Where a button stands in the window, off its edges so that what is drawn
/// outside its box is seen
const INSET: f32 = 8.0;
const OVER: Point = Point::new(INSET + 12.0, INSET + 16.0);

const LOOKS: [ButtonLook; 7] = [
    ButtonLook::Primary,
    ButtonLook::Secondary,
    ButtonLook::Tertiary,
    ButtonLook::Destructive,
    ButtonLook::TertiaryDestructive,
    ButtonLook::Icon,
    ButtonLook::Plain,
];

/// A button in each way it can be shown
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    Rest,
    Hovered,
    /// The pointer went down on it and is over it
    Pressed,
    Focused,
    Disabled,
}

const SHOWN: [Shown; 5] = [
    Shown::Rest,
    Shown::Hovered,
    Shown::Pressed,
    Shown::Focused,
    Shown::Disabled,
];

/// Which button is drawn, and in what
#[derive(Clone, Copy, Debug)]
struct Case {
    look: ButtonLook,
    selected: bool,
    compact: bool,
}

impl Case {
    fn button(self, shown: Shown) -> Button<'static, ()> {
        let icon = || widget::icon::from_name("edit-copy-symbolic");
        let button = if self.look == ButtonLook::Icon {
            Button::icon(icon().icon(), "Copy", Tip::text("Copy"))
        } else {
            Button::new(self.look, "Copy")
                .leading_icon(icon().handle())
                .compact(self.compact)
        };
        button
            .selected(self.selected)
            .on_press_maybe((shown != Shown::Disabled).then_some(()))
    }

    fn kits(self, shown: Shown) -> Element<'static, ()> {
        self.button(shown).assemble().0
    }

    /// The same content in libcosmic's button
    fn toolkits(self, shown: Shown) -> Element<'static, ()> {
        let mut button = self.button(shown);
        let (width, inset) = if button.is_compact() {
            (Length::Fixed(control_height()), 0.0)
        } else {
            (Length::Shrink, self.look.inset())
        };
        let (content, _) = button.content();
        let class = || old::class(self.look, self.selected, None, None, false, None);
        let old = widget::button::custom(content)
            .class(class())
            .padding(Padding::from([0.0, inset]))
            .width(width)
            .height(Length::Fixed(control_height()))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .on_press_maybe(button.on_press);
        outlined(old.into(), class(), shown)
    }
}

/// `button` with the keyboard's outline over it where it is shown focused,
/// against the fill that `class` draws, as it was drawn round libcosmic's
fn outlined(
    content: Element<'static, ()>,
    class: theme::Button,
    shown: Shown,
) -> Element<'static, ()> {
    if shown != Shown::Focused {
        return content;
    }
    Element::new(Outlined { content, class })
}

struct Outlined {
    content: Element<'static, ()>,
    class: theme::Button,
}

impl Widget<(), Theme, Renderer> for Outlined {
    forward_widget!((), Theme, Renderer; children, diff, size, layout);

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
        use cosmic::widget::button::Catalog;
        let button = self.content.as_widget();
        button.draw_in(
            &tree.children,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let drawn = theme.active(false, false, &self.class);
        let solid = match drawn.background {
            Some(Background::Color(fill)) if fill.a >= 1.0 => Some(fill),
            _ => None,
        };
        let radius = drawn.border_radius;
        crate::keyboard_target::draw_outline(renderer, layout.bounds(), radius, solid, theme);
    }
}

/// `element` in `theme` on the page's colour, shown as `shown` says, at
/// `scale` times its size. The words and the icons are given two colours, so
/// that a button which takes one for the other is seen
fn draw(
    element: Element<'static, ()>,
    theme: &Theme,
    shown: Shown,
    (size, scale): (Size, f32),
    [text_color, icon_color]: [Color; 2],
) -> Vec<u8> {
    let mut renderer = renderer();
    let view = widget::container(element).padding(INSET);
    let mut ui = UserInterface::build(view, size, Cache::default(), &mut renderer);
    if shown == Shown::Focused {
        let mut focus = operation::focusable::focus_next::<()>();
        ui.operate(&renderer, &mut focus);
        if let operation::Outcome::Chain(mut next) = focus.finish() {
            ui.operate(&renderer, next.as_mut());
        }
    }
    let cursor = match shown {
        Shown::Hovered | Shown::Pressed => mouse::Cursor::Available(OVER),
        // A disabled button does not say that the pointer is over it
        Shown::Disabled => mouse::Cursor::Available(OVER),
        Shown::Rest | Shown::Focused => mouse::Cursor::Unavailable,
    };
    let mut events = Vec::new();
    if shown == Shown::Pressed {
        let down = mouse::Event::ButtonPressed(mouse::Button::Left);
        events.push(Event::Mouse(down));
    }
    let _ = ui.update(
        &events,
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut Vec::new(),
    );
    let style = Style {
        text_color,
        icon_color,
        scale_factor: f64::from(scale),
    };
    ui.draw(&mut renderer, theme, &style, cursor);
    let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    renderer.screenshot(pixels, scale, theme.cosmic().bg_color().into())
}

/// The colours given to the words and the icons
const GIVEN: [Color; 2] = [
    Color::from_rgb(0.8, 0.1, 0.1),
    Color::from_rgb(0.1, 0.1, 0.8),
];

fn themes() -> [(&'static str, Theme); 2] {
    [("light", Theme::light()), ("dark", Theme::dark())]
}

/// Every look, chosen and not, with a label and compact, in every state, in
/// light and dark, at an interface size of 14 and of 18: not a pixel differs
/// from libcosmic's button in the classes the kit gave it.
///
/// What this holds is the software renderer's frame, at a scale of 1, in the
/// default themes. It says nothing of a fractional scale, of the renderer on
/// the graphics card or of an accent that can be seen through.
#[test]
fn every_look_is_drawn_as_libcosmics_button_drew_it() {
    let mut frames = std::collections::HashSet::new();
    for size in [InterfaceSize::Fourteen, InterfaceSize::Eighteen] {
        let _size = WithInterfaceSize::set(size);
        for (mode, theme) in themes() {
            for case in cases() {
                for shown in SHOWN {
                    let new = draw(case.kits(shown), &theme, shown, (SIZE, 1.0), GIVEN);
                    let old = draw(case.toolkits(shown), &theme, shown, (SIZE, 1.0), GIVEN);
                    let differ = new
                        .chunks(4)
                        .zip(old.chunks(4))
                        .filter(|(a, b)| a != b)
                        .count();
                    assert_eq!(differ, 0, "{size:?}, {mode}, {case:?}, {shown:?}: pixels");
                    frames.insert(new);
                }
            }
        }
    }
    // The frames are of different buttons, and not of nothing
    assert!(frames.len() > 150, "{} different frames", frames.len());
}

fn cases() -> impl Iterator<Item = Case> {
    LOOKS.into_iter().flat_map(|look| {
        let compact: &[bool] = if look == ButtonLook::Icon {
            &[true]
        } else {
            &[false, true]
        };
        compact.iter().flat_map(move |&compact| {
            [false, true].map(|selected| Case {
                look,
                selected,
                compact,
            })
        })
    })
}

const ENTRIES: [(Prominence, bool); 3] = [
    (Prominence::NonProminent, false),
    (Prominence::NonProminent, true),
    (Prominence::Prominent, true),
];

fn words() -> Element<'static, ()> {
    TextStyle::InterfaceEmphasised.text("Harbour").into()
}

fn entry(
    (prominence, current): (Prominence, bool),
    shown: Shown,
    fills: bool,
) -> [Element<'static, ()>; 2] {
    let message = (shown != Shown::Disabled).then_some(());
    let class = || old::navigation_class(prominence, current);
    let width = if fills { Length::Fill } else { Length::Shrink };
    let mut new = NavigationButton::new(words(), prominence, current)
        .on_press_maybe(message)
        .width(width);
    let mut old = widget::button::custom(words())
        .class(class())
        .on_press_maybe(message)
        .width(width);
    // An entry of a list is given a height and a padding; the other has the
    // padding it is made with, and is as high as its words
    if fills {
        new = new.padding([0.0, 12.0]).height(control_height());
        old = old
            .padding([0.0, 12.0])
            .height(control_height())
            .align_y(Alignment::Center);
    }
    [new.into(), outlined(old.into(), class(), shown)]
}

/// The same of a navigation entry, prominent and not, current and not, as
/// wide as its words and as wide as its list
#[test]
fn a_navigation_entry_is_drawn_as_libcosmics_button_drew_it() {
    for size in [InterfaceSize::Fourteen, InterfaceSize::Eighteen] {
        let _size = WithInterfaceSize::set(size);
        for (mode, theme) in themes() {
            for kind in ENTRIES {
                for (shown, fills) in SHOWN.into_iter().flat_map(|s| [(s, false), (s, true)]) {
                    let [new, old] = entry(kind, shown, fills)
                        .map(|entry| draw(entry, &theme, shown, (SIZE, 1.0), GIVEN));
                    assert!(
                        new == old,
                        "{size:?}, {mode}, {kind:?}, {shown:?}, fills {fills}: the frames differ"
                    );
                }
            }
        }
    }
}

/// Pictures for a person to look at: every look in every state, the kit's
/// and [`old`] in libcosmic's button, in light and dark, at twice its size.
/// Each is a PPM file in the directory named by `HOUSEHOLD_EVIDENCE_DIR`. It
/// asserts nothing
#[test]
#[ignore = "writes pictures: set HOUSEHOLD_EVIDENCE_DIR"]
fn evidence() {
    const ROOM: Size = Size::new(112.0, 48.0);
    const SCALE: f32 = 2.0;
    let dir = std::env::var_os("HOUSEHOLD_EVIDENCE_DIR").expect("HOUSEHOLD_EVIDENCE_DIR");
    let dir = std::path::PathBuf::from(dir);
    for (mode, theme) in themes() {
        let given = [theme.cosmic().on_bg_color().into(); 2];
        let picture = |name: String, whose: &str, element, shown| {
            let rgba = draw(element, &theme, shown, (ROOM, SCALE), given);
            let (wide, high) = (ROOM.width * SCALE, ROOM.height * SCALE);
            let mut ppm = format!("P6\n{wide} {high}\n255\n").into_bytes();
            for pixel in rgba.as_chunks::<4>().0 {
                ppm.extend_from_slice(&pixel[..3]);
            }
            let file = dir.join(format!("{mode}_{name}_{whose}_{shown:?}.ppm"));
            std::fs::write(file, ppm).expect("write the picture");
        };
        for shown in SHOWN {
            for case in cases() {
                let form = match (case.compact, case.selected) {
                    (false, false) => "labelled",
                    (false, true) => "labelled-chosen",
                    (true, false) => "square",
                    (true, true) => "square-chosen",
                };
                let name = format!("{:?}-{form}", case.look);
                picture(name.clone(), "new", case.kits(shown), shown);
                picture(name, "old", case.toolkits(shown), shown);
            }
            for kind in ENTRIES {
                let name = match kind {
                    (Prominence::NonProminent, false) => "Entry",
                    (Prominence::NonProminent, true) => "Entry-current",
                    (Prominence::Prominent, _) => "Entry-prominent",
                };
                let [new, old] = entry(kind, shown, false);
                picture(name.into(), "new", new, shown);
                picture(name.into(), "old", old, shown);
            }
        }
    }
}
