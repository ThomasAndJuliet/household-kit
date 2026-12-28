// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::test_renderer::renderer;
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::runtime::{UserInterface, user_interface::Cache};
use cosmic::iced::{keyboard, window};
use std::time::Instant;

fn choices(middle: Option<usize>) -> Vec<Choice<usize>> {
    [Some(1), middle, Some(3)]
        .into_iter()
        .enumerate()
        .map(|(index, message)| Choice {
            label: format!("Choice {}", index + 1),
            icon: None,
            message,
            tip: (index == 1).then(|| "Second choice explanation".into()),
        })
        .collect()
}

fn lay_out(
    element: &mut Element<'_, usize>,
    tree: &mut Tree,
    renderer: &Renderer,
    width: f32,
) -> layout::Node {
    tree.diff(element.as_widget_mut());
    element.as_widget_mut().layout(
        tree,
        renderer,
        &layout::Limits::new(Size::ZERO, Size::new(width, 100.0)),
    )
}

/// A toggle, not a button: the Interface line and 6 tall, at every
/// interface size (26, 28, 30)
#[test]
fn the_bar_is_a_toggles_height() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    use crate::view::InterfaceSize;
    for (size, toggle) in [
        (InterfaceSize::Fourteen, 26.0),
        (InterfaceSize::Sixteen, 28.0),
        (InterfaceSize::Eighteen, 30.0),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let mut control = view(choices(None), Some(0), None, false);
        let node = lay_out(&mut control, &mut tree, &renderer, 900.0);
        assert_eq!(node.size().height, toggle, "{size:?}");
        for part in Layout::new(&node).children().skip(1) {
            assert_eq!(part.bounds().height, toggle, "{size:?}");
        }
    }
}

#[test]
fn segment_bounds_fill_the_bar_and_scale_down_with_it() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut control = view(choices(None), Some(0), Some(70.0), true);
    // Three parts of 70 and the outline at both ends, where there is room
    for (available, expected) in [(400.0, 212.0), (111.0, 111.0), (0.0, 0.0)] {
        let node = lay_out(&mut control, &mut tree, &renderer, available);
        assert_eq!(node.size(), Size::new(expected, toggle_height()));
        // The parts share the room inside the bar's outline equally; their
        // regions (tooltips, hover) tile the whole bar, over the outline
        let part = (expected - 2.0 * OUTLINE).max(0.0) / 3.0;
        let regions: Vec<_> = Layout::new(&node).children().skip(1).collect();
        assert_eq!(regions.len(), 3);
        let mut end = 0.0;
        for (index, region) in regions.iter().enumerate() {
            let bounds = region.bounds();
            assert_eq!(bounds.x, end, "{index}");
            assert_eq!(bounds.y, 0.0);
            assert_eq!(bounds.height, toggle_height());
            let inner = if index == 0 || index == 2 {
                bounds.width - OUTLINE
            } else {
                bounds.width
            };
            if expected > 0.0 {
                assert!((inner - part).abs() < 0.01, "{index}: {bounds:?}");
            }
            end = bounds.x + bounds.width;
        }
        assert_eq!(end, expected);
    }
    for count in [0, 1] {
        let mut control = view(
            choices(None).into_iter().take(count).collect(),
            Some(5),
            Some(70.0),
            false,
        );
        let node = lay_out(&mut control, &mut tree, &renderer, 400.0);
        // No parts, no outline
        let outline = if count == 0 { 0.0 } else { 2.0 * OUTLINE };
        assert_eq!(
            node.size(),
            Size::new(count as f32 * 70.0 + outline, toggle_height())
        );
    }
}

#[test]
fn icon_slots_restore_only_when_the_widest_label_fits_in_full() {
    let renderer = renderer();
    // At the largest size, where a label is widest
    let _size =
        crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Eighteen);
    let padding = 2.0 * crate::spacing::SPACE_S;
    let icon_slot = f32::from(LABEL.letter_sized()) + crate::spacing::SPACE_XXS;
    let widest_label = "Longest choice";
    let widest_width = label_width(widest_label);
    assert!(widest_width > label_width("…"));
    let breakpoint = preferred_part_width(widest_label, true);
    assert_eq!(breakpoint, (padding + icon_slot + widest_width).ceil());
    assert_eq!(
        preferred_part_width(widest_label, false),
        (padding + widest_width).ceil(),
    );
    let mut choices = choices(None);
    choices[0].icon = Some(icon::from_name("folder-symbolic").size(16).icon());
    choices[2].label = widest_label.into();
    let mut control = Control::new(choices, Some(0), Some(breakpoint + 2.0), true);
    let mut tree = Tree::new(&control as &dyn Widget<usize, Theme, Renderer>);

    for (width, fits) in [
        (breakpoint - 0.5, false),
        (breakpoint + 0.5, true),
        (breakpoint - 0.5, false),
    ] {
        let node = control.layout(
            &mut tree,
            &renderer,
            // Three parts of `width` inside the outline
            &layout::Limits::new(Size::ZERO, Size::new(width * 3.0 + 2.0 * OUTLINE, 100.0)),
        );
        for (entity, region) in control
            .model
            .iter()
            .zip(Layout::new(&node).children().skip(1))
        {
            let has_icon = control.model.icon(entity).is_some();
            assert_eq!(has_icon, fits);
            let text_budget =
                region.bounds().width - padding - if has_icon { icon_slot } else { 0.0 };
            let label = control.model.text(entity).expect("choice label");
            assert!(
                text_budget >= label_width(label),
                "{label} must fit at segment width {width}, with icon slot {has_icon}",
            );
        }
    }
}

/// The bar's words are the module's: wider at a larger interface size, by
/// the label in the wider of its two styles, and a toggle high at each.
/// Its own width is its parts and the outline round them
#[test]
fn natural_width_follows_the_interface_size() {
    use crate::view::InterfaceSize;
    let renderer = renderer();
    let mut widths = Vec::new();
    for size in InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let mut tree = Tree::empty();
        let mut control = view(choices(None), Some(0), None, false);
        let node = lay_out(&mut control, &mut tree, &renderer, 900.0);
        let label = TextStyle::Interface
            .width_of("Choice 3")
            .max(TextStyle::InterfaceEmphasised.width_of("Choice 3"));
        let part = (2.0 * crate::spacing::SPACE_S + label).ceil();
        assert_eq!(node.size().width, 3.0 * part + 2.0 * OUTLINE, "{size:?}");
        assert_eq!(node.size().height, toggle_height(), "{size:?}");
        widths.push(node.size().width);
    }
    assert!(widths.is_sorted_by(|a, b| a < b), "{widths:?}");
}

/// A window kept between builds, as the event loop keeps it, and drawn
struct Kept {
    renderer: Renderer,
    cache: Cache,
}

/// The window the pictures are of
const PAGE: Size = Size::new(480.0, 80.0);
/// How far inside the window what is drawn stands, clear of its corners
const INSIDE: f32 = 20.0;

impl Kept {
    fn new() -> Self {
        Self {
            renderer: renderer(),
            cache: Cache::default(),
        }
    }

    /// `content` [`INSIDE`] the top left of the window, on the light
    /// theme's background, as it is drawn
    fn drawn(&mut self, content: Element<'_, usize>) -> Vec<u8> {
        use cosmic::iced::advanced::renderer::{Headless, Style};
        let page: Element<'_, usize> =
            widget::container(widget::column::with_children(vec![content]))
                .class(theme::Container::Background)
                .padding(INSIDE)
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(page, PAGE, cache, &mut self.renderer);
        let theme = Theme::light();
        let style = Style {
            text_color: theme.cosmic().on_bg_color().into(),
            ..Style::default()
        };
        ui.draw(
            &mut self.renderer,
            &theme,
            &style,
            mouse::Cursor::Unavailable,
        );
        self.cache = ui.into_cache();
        self.renderer.screenshot(
            Size::new(PAGE.width as u32, PAGE.height as u32),
            1.0,
            Color::BLACK,
        )
    }
}

/// What is drawn over the ground in some part of a picture
#[derive(Clone, Copy, Debug)]
struct Ink {
    /// How wide and how tall it is, and the row it starts at
    wide: usize,
    tall: usize,
    top: usize,
    /// How many pixels of it there are: more in a heavier font
    marked: usize,
}

/// What is drawn over the ground inside `within` of a picture of the
/// window. The ground is the colour most of `within` has.
fn ink(picture: &[u8], within: Rectangle) -> Ink {
    let pixel = |x: usize, y: usize| {
        let i = (y * PAGE.width as usize + x) * 4;
        [picture[i], picture[i + 1], picture[i + 2]]
    };
    let (left, top) = (within.x.ceil() as usize, within.y.ceil() as usize);
    let right = (within.x + within.width).floor() as usize;
    let bottom = (within.y + within.height).floor() as usize;
    let all = || (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    let mut counts = std::collections::HashMap::<[u8; 3], usize>::new();
    for (x, y) in all() {
        *counts.entry(pixel(x, y)).or_default() += 1;
    }
    let ground = counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map_or([0; 3], |(colour, _)| colour);
    let marked: Vec<(usize, usize)> = all()
        .filter(|&(x, y)| (0..3).any(|i| pixel(x, y)[i].abs_diff(ground[i]) > 48))
        .collect();
    let xs = marked.iter().map(|&(x, _)| x);
    let ys = marked.iter().map(|&(_, y)| y);
    let (Some(x0), Some(x1), Some(y0), Some(y1)) =
        (xs.clone().min(), xs.max(), ys.clone().min(), ys.max())
    else {
        panic!("nothing is drawn in {within:?}");
    };
    Ink {
        wide: x1 - x0 + 1,
        tall: y1 - y0 + 1,
        top: y0,
        marked: marked.len(),
    }
}

/// What is drawn of the label of part `index` of `count`, in a picture of
/// a bar that takes `room`: clear of the bar's outline and its round ends
fn label(picture: &[u8], room: Size, count: usize, index: usize) -> Ink {
    let part = room.width / count as f32;
    let within = Rectangle::new(
        Point::new(INSIDE + part * index as f32 + 8.0, INSIDE + 3.0),
        Size::new(part - 16.0, room.height - 6.0),
    );
    ink(picture, within)
}

/// What is drawn of `words` set alone in `style`, centred in a bar's
/// `height`
fn alone(style: TextStyle, words: &str, height: f32) -> Ink {
    let centred = widget::container(style.text(words.to_owned()))
        .height(height)
        .align_y(Alignment::Center);
    ink(
        &Kept::new().drawn(centred.into()),
        Rectangle::new(
            Point::new(INSIDE, INSIDE + 3.0),
            Size::new(PAGE.width - 2.0 * INSIDE, height - 6.0),
        ),
    )
}

/// A bar at its own width shows every label whole. The parts stand inside
/// the bar's outline, so what the bar prefers is its parts and the outline
/// at both ends: "Terminal", chosen beside "On", is as wide as the word
/// set alone, at each interface size.
#[test]
fn a_bar_at_its_own_width_shows_its_widest_label_whole() {
    let mut widths = Vec::new();
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let bar = || {
            let choices = ["On", "Terminal"]
                .into_iter()
                .enumerate()
                .map(|(index, label)| Choice {
                    label: label.into(),
                    icon: None,
                    message: Some(index),
                    tip: None,
                })
                .collect();
            view(choices, Some(1), None, false)
        };
        let room = lay_out(&mut bar(), &mut Tree::empty(), &renderer(), 900.0).size();
        let drawn = label(&Kept::new().drawn(bar()), room, 2, 1).wide;
        let whole = alone(CHOSEN, "Terminal", room.height).wide;
        widths.push((size, drawn, whole));
    }
    assert!(
        widths
            .iter()
            .all(|(_, drawn, whole)| drawn.abs_diff(*whole) <= 1),
        "at each size, how wide in the bar and alone: {widths:?}"
    );
}

/// A bar's labels are the module's type: an unchosen part's is the
/// Interface style and the chosen part's the emphasised one, at each
/// interface size, in the style's size, on the style's line. Each is as
/// wide, as tall and as heavy as the same words set alone in that style,
/// and stands in the same rows as those words centred in the bar's height.
#[test]
fn a_bars_labels_are_drawn_in_the_modules_type() {
    // As heavy: within a twentieth, where the emphasised style marks a
    // quarter more pixels than the plain one
    let as_heavy = |a: usize, b: usize| a.abs_diff(b) * 20 <= b;
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let bar = || view(choices(Some(2)), Some(0), None, false);
        let room = lay_out(&mut bar(), &mut Tree::empty(), &renderer(), 900.0).size();
        let picture = Kept::new().drawn(bar());
        let same = |drawn: Ink, wanted: Ink, what: &str| {
            assert!(
                drawn.wide.abs_diff(wanted.wide) <= 1
                    && drawn.tall == wanted.tall
                    && drawn.top == wanted.top
                    && as_heavy(drawn.marked, wanted.marked),
                "{what} at {size:?}: drawn {drawn:?}, the style alone {wanted:?}"
            );
        };
        let chosen = alone(CHOSEN, "Choice 1", room.height);
        same(label(&picture, room, 3, 0), chosen, "the chosen part");
        same(
            label(&picture, room, 3, 1),
            alone(LABEL, "Choice 2", room.height),
            "an unchosen part",
        );
        // The measure tells the two styles apart
        let plain = alone(LABEL, "Choice 1", room.height);
        assert!(
            !as_heavy(plain.marked, chosen.marked),
            "{plain:?} {chosen:?}"
        );
    }
}

/// A bar kept in the tree while the interface size changes is drawn as a
/// bar built at the new size is: the toolkit's paragraphs of its labels,
/// which it keeps under each label and its font, are made anew
#[test]
fn a_bar_kept_through_a_change_of_size_knows_it() {
    use crate::view::InterfaceSize;
    let bar = || view(choices(Some(2)), Some(0), None, false);
    let mut kept = Kept::new();
    let at_fourteen = {
        let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
        kept.drawn(bar())
    };
    let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let through = kept.drawn(bar());
    let built = Kept::new().drawn(bar());
    assert!(at_fourteen != built, "the bar is drawn differently at 18");
    assert!(
        through == built,
        "the bar kept from 14 is drawn as one built at 18"
    );
}

/// A black square of four pixels, for an icon that is told from a label
const BLACK: [u8; 16] = [0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255];

/// What a part prefers is a whole number of pixels, at every interface
/// size: a caller told to give neighbouring bars one `part_width` can give
/// this, and a part exactly as wide loses nothing of its label to a
/// fraction when its insets are taken off again
#[test]
fn a_parts_preferred_width_is_whole_pixels() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        for (label, slot) in [("Terminal", false), ("On", true), ("Choice 1", false)] {
            let width = preferred_part_width(label, slot);
            assert_eq!(width.fract(), 0.0, "{label} at {size:?}: {width}");
            assert!(
                width >= 2.0 * crate::spacing::SPACE_S + label_width(label),
                "{label} at {size:?}"
            );
        }
    }
}

/// `element` as it is drawn in `tree` at `node`, alone on white
fn picture(
    element: &Element<'_, usize>,
    tree: &Tree,
    node: &layout::Node,
    renderer: &mut Renderer,
) -> Vec<u8> {
    use cosmic::iced::advanced::renderer::{Headless, Style};
    let theme = Theme::light();
    element.as_widget().draw(
        tree,
        renderer,
        &theme,
        &Style {
            text_color: theme.cosmic().on_bg_color().into(),
            ..Style::default()
        },
        Layout::new(node),
        mouse::Cursor::Unavailable,
        &Rectangle::with_size(PAGE),
    );
    renderer.screenshot(
        Size::new(PAGE.width as u32, PAGE.height as u32),
        1.0,
        Color::WHITE,
    )
}

/// A bar that is kept and not built again while the interface size changes
/// (a view kept by the toolkit's `lazy`, which is not shown to the tree
/// again) fixed nothing of type when it was built: laid out at 18, the bar
/// built at 14 is as wide and as high as one built at 18, and is drawn as
/// that one is. One part has an icon. It is so whether the bar was given its
/// tree at 14, and was on screen there, or is first given one at 18.
#[test]
fn a_bar_kept_and_not_built_again_is_laid_out_as_text_is_set_then() {
    use crate::view::InterfaceSize;
    let bar = || {
        let mut choices = choices(Some(2));
        choices[0].icon = Some(icon::icon(icon::from_raster_pixels(2, 2, &BLACK[..])));
        view(choices, Some(1), None, false)
    };
    let limits = layout::Limits::new(Size::ZERO, Size::new(460.0, 100.0));
    let made = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
    let mut on_screen = bar();
    let mut its_tree = Tree::new(on_screen.as_widget());
    let at_fourteen = on_screen
        .as_widget_mut()
        .layout(&mut its_tree, &renderer(), &limits)
        .size();
    let built_early = bar();
    drop(made);
    let _later = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let mut built = bar();
    let mut built_tree = Tree::new(built.as_widget());
    let wanted = built
        .as_widget_mut()
        .layout(&mut built_tree, &renderer(), &limits);
    assert!(wanted.size().width > at_fourteen.width);
    // Each picture from a renderer of its own, as the pictures of the
    // other tests are
    let fresh = picture(&built, &built_tree, &wanted, &mut renderer());
    let first_tree = Tree::new(built_early.as_widget());
    for (which, mut bar, mut tree) in [
        ("on screen at 14", on_screen, its_tree),
        ("built at 14, first shown at 18", built_early, first_tree),
    ] {
        let node = bar.as_widget_mut().layout(&mut tree, &renderer(), &limits);
        assert_eq!(node.size(), wanted.size(), "{which}");
        assert_eq!(node.size().height, toggle_height(), "{which}");
        let drawn = picture(&bar, &tree, &node, &mut renderer());
        assert!(drawn == fresh, "{which}: not drawn as one built at 18");
    }
}

/// A part's icon is letter-sized beside its label, at every interface
/// size: a black square for an icon is drawn 16, 18 and 20 across
#[test]
fn a_parts_icon_is_letter_sized_at_every_interface_size() {
    for size in crate::view::InterfaceSize::ALL {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let square = icon::icon(icon::from_raster_pixels(2, 2, &BLACK[..]));
        let choices = vec![
            Choice {
                label: String::new(),
                icon: Some(square),
                message: Some(1),
                tip: None,
            },
            Choice {
                label: "Other".into(),
                icon: None,
                message: Some(2),
                tip: None,
            },
        ];
        let part = 120.0;
        let picture = Kept::new().drawn(view(choices, Some(1), Some(part), false));
        // The black of the first part is the square's alone: its label is
        // empty, and the outline is grey
        let black: Vec<(usize, usize)> = (INSIDE as usize..(INSIDE + toggle_height()) as usize)
            .flat_map(|y| (INSIDE as usize..(INSIDE + part) as usize).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let i = (y * PAGE.width as usize + x) * 4;
                picture[i..i + 3].iter().all(|&channel| channel < 96)
            })
            .collect();
        let span = |of: fn(&(usize, usize)) -> usize| {
            let all = black.iter().map(of);
            all.clone().max().unwrap_or(0) + 1 - all.min().unwrap_or(0)
        };
        let letter = usize::from(LABEL.letter_sized());
        // Across, the square starts on a whole pixel. Down, it is centred
        // in a part whose middle can fall between two pixels, and its
        // first and last rows are then half drawn and not black
        assert_eq!(span(|at| at.0), letter, "{size:?}");
        assert!((letter - 2..=letter).contains(&span(|at| at.1)), "{size:?}");
    }
}

/// The toolkit's own control, shown a change of size alone, keeps the
/// paragraphs it shaped at the old size: that is the fault the bar works
/// round in `settle`, until the control is the kit's own on iced. This test
/// is of the toolkit, not of the kit, and it tells whether a move of the
/// libcosmic pin changes the toolkit: if the toolkit then shapes a label
/// again when its size changes, the control below is drawn at 18 as a new
/// one is, this fails, and the work-round (`settle`'s showing in another
/// font, and `undrawn_font`) can be taken out.
#[test]
fn the_toolkit_keeps_a_labels_paragraph_through_a_change_of_size() {
    use crate::view::InterfaceSize;
    use cosmic::iced::advanced::renderer::{Headless, Style};
    type Native<'a> = dyn Widget<Entity, Theme, Renderer> + 'a;
    let limits = layout::Limits::new(Size::new(400.0, 30.0), Size::new(400.0, 30.0));
    // Each picture from a renderer of its own
    let drawn = |native: &mut Native<'_>, tree: &mut Tree| {
        let mut renderer = renderer();
        let node = native.layout(tree, &renderer, &limits);
        let theme = Theme::light();
        native.draw(
            tree,
            &mut renderer,
            &theme,
            &Style {
                text_color: theme.cosmic().on_bg_color().into(),
                ..Style::default()
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(PAGE),
        );
        renderer.screenshot(
            Size::new(PAGE.width as u32, PAGE.height as u32),
            1.0,
            Color::WHITE,
        )
    };
    let control = Control::new(choices(Some(2)), Some(0), None, false);
    let made = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
    let mut tree = {
        let mut native = control.native(None, 400.0);
        let mut tree = Tree::new(&native as &Native<'_>);
        native.diff(&mut tree);
        drawn(&mut native, &mut tree);
        tree
    };
    drop(made);
    let _later = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let mut native = control.native(None, 400.0);
    native.diff(&mut tree);
    let through = drawn(&mut native, &mut tree);
    let mut fresh_tree = Tree::new(&native as &Native<'_>);
    native.diff(&mut fresh_tree);
    let fresh = drawn(&mut native, &mut fresh_tree);
    let mut again_tree = Tree::new(&native as &Native<'_>);
    native.diff(&mut again_tree);
    assert!(
        fresh == drawn(&mut native, &mut again_tree),
        "two new controls are drawn alike, so a difference below is the kept paragraphs'"
    );
    assert!(
        through != fresh,
        "this libcosmic shapes a label again when its size changes, which the one \
         pinned before did not: take the work-round out of the segmented control \
         (`settle`, `undrawn_font`)"
    );
}

/// And it keeps its keyboard focus through that change, on the part that
/// had it: only the paragraphs are stale, so only they are remade. The
/// second part is pressed at 14; at 18, Enter activates it again.
#[test]
fn a_bar_keeps_its_keyboard_focus_through_a_change_of_size() {
    use crate::view::InterfaceSize;
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut messages = Vec::new();
    let mut send = |control: &mut Element<'_, usize>,
                    tree: &mut Tree,
                    node: &layout::Node,
                    event: &Event,
                    cursor: mouse::Cursor| {
        control.as_widget_mut().update(
            tree,
            event,
            Layout::new(node),
            cursor,
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(400.0, 100.0)),
        );
    };
    let key = keyboard::Key::Named(keyboard::key::Named::Enter);
    let enter = Event::Keyboard(keyboard::Event::KeyReleased {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
    });
    {
        let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Fourteen);
        let mut control = view(choices(Some(2)), Some(0), Some(70.0), false);
        let node = lay_out(&mut control, &mut tree, &renderer, 400.0);
        let at = mouse::Cursor::Available(Point::new(105.0, toggle_height() / 2.0));
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        send(&mut control, &mut tree, &node, &press, at);
        send(&mut control, &mut tree, &node, &release, at);
    }
    let _size = crate::text_style::tests::WithInterfaceSize::set(InterfaceSize::Eighteen);
    let mut control = view(choices(Some(20)), Some(1), Some(70.0), false);
    let node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    send(
        &mut control,
        &mut tree,
        &node,
        &enter,
        mouse::Cursor::Unavailable,
    );
    assert_eq!(messages, [2, 20]);
}

#[test]
fn disabled_choice_keeps_its_own_hover_region_at_narrow_width() {
    let mut renderer = renderer();
    let owner = crate::window::WindowUi::<()>::new(crate::window::fixture::icon);
    let control = view(choices(None), Some(0), Some(70.0), true);
    let root: Element<'_, _> = owner.mount(control, Vec::new(), |message| message).into();
    let mut ui = UserInterface::build(
        root,
        Size::new(111.0, 300.0),
        Cache::default(),
        &mut renderer,
    );
    let position = Point::new(55.0, toggle_height() / 2.0);
    let cursor = mouse::Cursor::Available(position);
    let mut messages = Vec::new();
    let start = Instant::now();
    for event in [
        Event::Mouse(mouse::Event::CursorMoved { position }),
        Event::Window(window::Event::RedrawRequested(
            start + crate::popup::INFORMATION_DELAY * 2,
        )),
    ] {
        ui.update(
            &[event],
            cursor,
            &mut renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut messages,
        );
    }
    let anchors = owner.anchors();
    let source = anchors.hovered().expect("disabled segment hover source");
    assert!(anchors.information_visible(&source));
    assert_eq!(
        anchors.visible(&source),
        // The second of three parts sharing 111 px inside the outline
        Some(Rectangle::new(
            Point::new(OUTLINE + (111.0 - 2.0 * OUTLINE) / 3.0, 0.0),
            Size::new((111.0 - 2.0 * OUTLINE) / 3.0, toggle_height())
        ))
    );
}

#[test]
fn alt_h_on_the_bar_opens_disabled_reasons_without_an_extra_focus_stop() {
    let mut renderer = renderer();
    let owner = crate::window::WindowUi::<()>::new(crate::window::fixture::icon);
    let control = view(choices(None), Some(0), Some(70.0), false);
    let root: Element<'_, _> = owner.mount(control, Vec::new(), |message| message).into();
    let mut ui = UserInterface::build(
        root,
        Size::new(250.0, 300.0),
        Cache::default(),
        &mut renderer,
    );
    let mut probe = crate::popup::FocusProbe::default();
    ui.operate(&renderer, &mut probe);
    let [id] = probe.ids.as_slice() else {
        panic!("the bar should have one native focus target");
    };
    ui.operate(
        &renderer,
        &mut operation::focusable::focus::<()>(id.clone()),
    );

    let key = keyboard::Key::Character("h".into());
    let alt_h = Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyH),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::ALT,
        text: None,
        repeat: false,
    });
    let mut published = Vec::new();
    let (_, statuses) = ui.update(
        &[alt_h],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut cosmic::iced::advanced::clipboard::Null,
        &mut published,
    );
    assert_eq!(statuses, [cosmic::iced::event::Status::Captured]);
    assert!(owner.anchors().information_visible(id));
    assert!(published.is_empty());
}

#[test]
fn native_pointer_and_keyboard_use_current_availability() {
    let renderer = renderer();
    let mut tree = Tree::empty();
    let mut control = view(choices(Some(2)), Some(0), Some(70.0), false);
    let mut node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    let at = |x| mouse::Cursor::Available(Point::new(x, toggle_height() / 2.0));
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    let key = keyboard::Key::Named(keyboard::key::Named::Enter);
    let enter = Event::Keyboard(keyboard::Event::KeyReleased {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
    });
    let mut messages = Vec::new();
    let mut send = |control: &mut Element<'_, usize>,
                    tree: &mut Tree,
                    node: &layout::Node,
                    event: &Event,
                    cursor: mouse::Cursor| {
        control.as_widget_mut().update(
            tree,
            event,
            Layout::new(node),
            cursor,
            &renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(Size::new(400.0, 100.0)),
        );
    };
    send(&mut control, &mut tree, &node, &press, at(105.0));
    send(&mut control, &mut tree, &node, &release, at(105.0));

    // Selection changes rebuild the view while native keyboard focus stays.
    control = view(choices(Some(20)), Some(1), Some(70.0), false);
    node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    send(
        &mut control,
        &mut tree,
        &node,
        &enter,
        mouse::Cursor::Unavailable,
    );

    // That same focused entity can be disabled in a later view.
    control = view(choices(None), Some(1), Some(70.0), false);
    node = lay_out(&mut control, &mut tree, &renderer, 400.0);
    send(
        &mut control,
        &mut tree,
        &node,
        &enter,
        mouse::Cursor::Unavailable,
    );
    send(&mut control, &mut tree, &node, &press, at(105.0));
    send(&mut control, &mut tree, &node, &release, at(105.0));
    assert_eq!(messages, [2, 20]);
}
