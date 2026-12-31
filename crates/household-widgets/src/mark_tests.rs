// SPDX-License-Identifier: GPL-3.0-only

//! What an icon marks (`mark.rs`, `view_icon.rs`): the hole that a mark stands in,
//! as the renderer draws it, and what a person is told of it.

use super::*;
use crate::test_renderer::renderer;
use crate::view::{
    ActionButton, Beside, Icon, IconButton, Label, Leaf, Level, MenuButton, Mistake,
    NavigationEntry, check,
};
use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::renderer::Headless as _;
use cosmic::iced::advanced::svg::Renderer as _;
use cosmic::iced::{Color, Point, Rectangle, Size};

/// Icons as applications have them: one that fills its canvas, one with a prolog, a
/// style, an id that ours has too and a mask, and one on a wider canvas
const ICONS: [&str; 3] = [
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>"#,
    r##"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><style>.a { fill: #2e3436 }</style><mask id="hole"><rect width="16" height="16" fill="#fff"/><circle cx="5" cy="9" r="2"/></mask><path class="a" mask="url(#hole)" d="M1 2h14v12H1z"/></svg>"##,
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="16" viewBox="0 0 18 16"><path d="M0 0h18v4H0zM3 6h11v10H3z"/></svg>"#,
];

fn icon(svg: &'static str) -> icon::Handle {
    icon::from_svg_bytes(svg.as_bytes()).symbolic(true)
}

fn count(n: u32) -> Sign {
    Sign::Count(NonZeroU32::new(n).expect("a count"))
}

fn signs() -> [Sign; 6] {
    [
        Sign::Finished,
        Sign::Waiting,
        count(1),
        count(9),
        count(10),
        count(100),
    ]
}

/// How dark each pixel is, from 0 to 255, of `picture` drawn `side` large at `scale`
fn drawn(picture: &icon::Handle, side: u32, scale: u32) -> Vec<u8> {
    let mut renderer = renderer();
    let icon::Data::Svg(handle) = &picture.data else {
        panic!("an SVG");
    };
    let size = side * scale;
    let bounds = Rectangle::new(Point::ORIGIN, Size::new(side as f32, side as f32));
    renderer.reset(bounds);
    let svg = svg::Svg::new(handle.clone()).color(Color::BLACK);
    renderer.draw_svg(svg, bounds, bounds);
    let pixels = renderer.screenshot(Size::new(size, size), scale as f32, Color::WHITE);
    pixels.chunks(4).map(|pixel| 255 - pixel[0]).collect()
}

/// How far the canvas's point `x`, `y` is outside `mark`: nought in it. A digit is
/// taken as its box.
fn outside(mark: Sign, x: f32, y: f32) -> f32 {
    let of_box = |left: f32, top: f32, right: f32, bottom: f32| {
        let beside = (left - x).max(x - right).max(0.0);
        beside.hypot((top - y).max(y - bottom).max(0.0))
    };
    match mark {
        Sign::Finished => ((x - 13.0).hypot(y - 3.0) - 3.0).max(0.0),
        Sign::Waiting => {
            let corners = [(13.0, 0.4), (16.0, 5.7), (10.0, 5.7)];
            let sides = [0, 1, 2].map(|n| (corners[n], corners[(n + 1) % 3]));
            // Left of a side is out of the triangle
            let is_in = sides
                .iter()
                .all(|((ax, ay), (bx, by))| (bx - ax) * (y - ay) >= (by - ay) * (x - ax));
            let from_side = sides.map(|((ax, ay), (bx, by))| {
                let (along, down) = (bx - ax, by - ay);
                let part = ((x - ax) * along + (y - ay) * down) / (along * along + down * down);
                let part = part.clamp(0.0, 1.0);
                (x - ax - part * along).hypot(y - ay - part * down)
            });
            let nearest = from_side.into_iter().fold(f32::INFINITY, f32::min);
            if is_in { 0.0 } else { (nearest - 0.3).max(0.0) }
        }
        Sign::Count(_) => of_box(10.0, 8.0, 16.0, 16.0),
    }
}

/// How much of the hole there is between `mark` and the icon, at the least: over a
/// digit it is 1, as the drawings of the library have it
fn gap(mark: Sign) -> f32 {
    match mark {
        Sign::Finished | Sign::Waiting => 2.0,
        Sign::Count(_) => 1.0,
    }
}

// The renderer draws the hole. Every pixel away from it is as it is in the icon
// alone; the mark is there; and between the two there is a ring with nothing in it,
// whatever the icon has there. At the two sizes and on the two screens.
#[test]
fn a_mark_stands_in_a_hole_in_the_icon() {
    for svg in ICONS {
        let icon = icon(svg);
        for mark in signs() {
            let marked = cut_into(&icon, mark).expect("a symbolic SVG in bytes");
            for (side, scale) in [(16, 1), (16, 2), (24, 1), (24, 2)] {
                let what = format!("{mark:?}, {side} at {scale}, in {svg}");
                let (plain, marked) = (drawn(&icon, side, scale), drawn(&marked, side, scale));
                let across = side * scale;
                // A pixel on the canvas
                let pixel = 16.0 / across as f32;
                let (mut in_mark, mut in_ring) = (0_u32, 0_u32);
                for (n, (was, is)) in plain.iter().zip(&marked).enumerate() {
                    let at = |n: u32| (n as f32 + 0.5) * pixel;
                    let (x, y) = (at(n as u32 % across), at(n as u32 / across));
                    let far = outside(mark, x, y);
                    if far > 2.4 + pixel {
                        assert!(was.abs_diff(*is) <= 2, "{x} {y}: {was} {is}, {what}");
                    } else if far == 0.0 {
                        in_mark += u32::from(*is > 200);
                    } else if far > pixel && far + pixel / 2.0 <= gap(mark) {
                        assert!(*is < 30, "{x} {y}: {is}, {what}");
                        in_ring += 1;
                    }
                }
                let drawn = in_mark as f32 * pixel * pixel;
                assert!(drawn > 6.0, "{drawn} of the mark, {what}");
                assert!(in_ring > 0 || scale == 1, "{what}");
            }
        }
    }
}

// The renderer leaves a picture out of an SVG that is in an SVG, so an icon with one
// in it is not cut: its mark stands beside it.
#[test]
fn an_icon_with_a_picture_in_it_is_left_whole() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><image width="16" height="16" href="data:image/png;base64,"/></svg>"#;
    for _ in 0..2 {
        assert!(cut_into(&icon(svg), Sign::Finished).is_none());
    }
}

// Each marked icon is a picture that the renderer reads, up to nine is a digit of
// its own, and above it there is one plus.
#[test]
fn a_count_is_a_digit_up_to_nine_and_then_a_plus() {
    let renderer = renderer();
    let cut = |svg, n| match cut_into(&icon(svg), count(n)).map(|icon| icon.data) {
        Some(icon::Data::Svg(picture)) => picture,
        _ => panic!("a symbolic SVG in bytes"),
    };
    for svg in ICONS {
        let mut digits: Vec<_> = (1..=9).map(|n| cut(svg, n)).collect();
        let plus = cut(svg, 10);
        assert_eq!(plus, cut(svg, 100));
        digits.push(plus);
        for (n, picture) in digits.iter().enumerate() {
            assert_eq!(renderer.measure_svg(picture), Size::new(16, 16), "{n}");
            assert!(!digits[..n].contains(picture), "{n}");
        }
    }
}

// What a mark says is told to whoever cannot make out the drawing: a count
// says of what, as the application has it. It is said by a silent icon too, and once.
#[test]
fn a_mark_is_told_in_words() {
    let icon = || icon(ICONS[0]);
    fn tip(leaf: &impl Leaf<'static, ()>) -> Option<String> {
        let tip = leaf.tip(Level::Preferred, 400.0, None);
        tip.and_then(|tip| tip.words().map(str::to_owned))
    }
    let says = |words: &str| Some(words.to_owned());
    let server = || Icon::new(icon(), "Build server");
    assert_eq!(tip(&server()), says("Build server"));
    let waits = server().mark(Mark::waiting("needs an answer"));
    assert_eq!(tip(&waits), says("Build server, needs an answer"));
    assert_eq!(tip(&Icon::silent(icon())), None);

    let running = || {
        let twelve = NonZeroU32::new(12).expect("a count");
        Mark::count(twelve, "12 running")
    };
    let twelve = || Icon::silent(icon()).mark(running());
    let button = IconButton::new(icon(), "Messages", ()).mark(running());
    assert_eq!(tip(&button), says("Messages\n12 running"));
    let label = Label::new("Messages").icon(twelve());
    let entry = NavigationEntry::new("Messages", ()).icon(twelve());
    assert_eq!(tip(&label), says("12 running"));
    assert_eq!(tip(&entry), says("12 running"));

    // And what assistive technology is told of each, all of it: what an icon says is
    // said once, whatever stands beside it, and a silent one says nothing
    #[cfg(feature = "a11y")]
    {
        use crate::navigation_style::{NavigationButton, Prominence};
        use cosmic::Element;
        use cosmic::iced::advanced::{Layout, layout::Limits, mouse, widget::Tree};
        use iced_accessibility::accesskit::Role;
        fn told(mut shown: Element<'static, ()>) -> Vec<(Role, Option<String>)> {
            let mut tree = Tree::new(&shown);
            tree.diff(&mut shown);
            let limits = Limits::new(Size::ZERO, Size::new(400.0, 64.0));
            let node = (shown.as_widget_mut()).layout(&mut tree, &renderer(), &limits);
            let pointer = mouse::Cursor::Unavailable;
            let told = shown.as_widget();
            let told = told.a11y_nodes(Layout::new(&node), &tree, pointer);
            let nodes = told.root().iter().chain(told.children());
            nodes
                .map(|node| (node.node().role(), node.node().label().map(str::to_owned)))
                .collect()
        }
        let of = |leaf: &dyn Fn() -> Element<'static, ()>| told(leaf());
        let picture = |words| (Role::Image, says(words));
        let text = |words| (Role::Paragraph, says(words));
        let control = |words| (Role::Button, says(words));
        let form = Level::Preferred;
        // Known by its name, so that its mark is beside it
        let by_name = || {
            let pin = icon::from_name("view-pin-symbolic");
            Icon::silent(pin).mark(Mark::finished("finished"))
        };
        assert_eq!(
            of(&|| waits.view(form)),
            [picture("Build server, needs an answer")]
        );
        assert_eq!(of(&|| twelve().view(form)), [picture("12 running")]);
        assert_eq!(of(&|| by_name().view(form)), [picture("finished")]);
        assert_eq!(of(&|| Icon::silent(icon()).view(form)), []);
        assert_eq!(
            of(&|| label.view(form)),
            [picture("12 running"), text("Messages")]
        );
        let plain = || Label::new("Messages").icon(Icon::silent(icon()));
        assert_eq!(of(&|| plain().view(form)), [text("Messages")]);
        // A control says it in its name
        assert_eq!(of(&|| button.view(form)), [control("Messages, 12 running")]);
        assert_eq!(of(&|| entry.view(form)), [control("Messages, 12 running")]);
        // In what is pressed as a whole the name says the words, and not the mark
        let whole = || {
            NavigationButton::new(label.view(form), Prominence::NonProminent, false)
                .name("Messages")
                .into()
        };
        assert_eq!(of(&whole), [control("Messages"), picture("12 running")]);
    }

    let renderer = renderer();
    assert_eq!(check::<(), _>(&waits, &renderer), []);
    assert_eq!(check::<(), _>(&twelve(), &renderer), []);
    assert_eq!(check::<(), _>(&button, &renderer), []);
    assert_eq!(check::<(), _>(&label, &renderer), []);
    assert_eq!(check::<(), _>(&entry, &renderer), []);

    // Words with nothing in them are a mistake, whatever shows the icon, and
    // nothing is said of them
    let empty = || server().mark(Mark::finished(" "));
    assert_eq!(tip(&empty()), says("Build server"));
    fn mistakes(leaf: &impl Leaf<'static, ()>) -> Vec<Mistake> {
        leaf.mistakes(&Beside::default())
    }
    let wordless = [Mistake::IconWithNoWords];
    let label = Label::new("Messages").icon(empty());
    let button = IconButton::new(icon(), "Messages", ()).mark(Mark::finished(""));
    let action = ActionButton::secondary("Messages", ()).icon(empty());
    let entry = NavigationEntry::new("Messages", ()).icon(empty());
    let menu = MenuButton::more("Messages").icon(empty());
    assert_eq!(mistakes(&empty()), wordless);
    assert_eq!(mistakes(&label), wordless);
    assert_eq!(mistakes(&button), wordless);
    assert_eq!(mistakes(&action), wordless);
    assert_eq!(mistakes(&entry), wordless);
    assert_eq!(mistakes(&menu), wordless);
}
