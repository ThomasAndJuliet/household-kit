// SPDX-License-Identifier: GPL-3.0-only

//! The widget of a list's scroller by itself, laid out as a holder lays it out.

use super::*;
use crate::test_renderer::renderer;
use crate::view::{self, ColumnWidth, Group, IntoPart, Kind, Label, ListState, Reveal, measures};

/// A list of three trees, each 100 high, under a heading 30 high, with
/// its boxes told and not planned.
fn listed(state: &ListState) -> Listed<'static, ()> {
    let hill = Group::new(Kind::SettingsSection, "hill").items(
        ["pine", "elm", "larch"],
        |tree| *tree,
        Label::new,
    );
    let list = view::list(state, |_| ()).groups([hill]);
    let scroller = list.in_one_column(ColumnWidth::up_to(measures::LABEL));
    let child: Child<'static, ()> = scroller.into_part().into();
    let list = child.part.note().list.clone().expect("a list's scroller");
    let mut boxes = Boxes::of(list.items.clone());
    boxes.column(0.0..100.0);
    boxes.group("hill".into(), 0.0..330.0);
    for (tree, top) in [30.0, 130.0, 230.0].into_iter().enumerate() {
        boxes.item(tree, top, 100.0);
    }
    let content = cosmic::widget::Space::new().width(100).height(330);
    let scrollable = cosmic::iced::widget::scrollable(content).height(Length::Fill);
    Listed::new(scrollable, list, boxes)
}

/// Lay `listed` out `height` high, and say how far it is scrolled.
fn top(listed: &mut Listed<'_, ()>, tree: &mut Tree, height: f32) -> f32 {
    let limits = layout::Limits::new(Size::ZERO, Size::new(100.0, height));
    let renderer = renderer();
    let node = listed.layout(tree, &renderer, &limits);
    let layout = Layout::new(&node);
    let stands = listed.probe(&mut tree.children, layout, &renderer, None);
    stands.expect("it scrolls").top
}

// One widget is laid out more than once, in rooms of other heights, before it is
// drawn. Each layout has the boxes and the place, and one that only measures
// makes no jump.
#[test]
fn one_widget_can_be_laid_out_again() {
    let mut state = ListState::new();
    let mut listed = listed(&state);
    let mut tree = Tree::new(&listed as &dyn Widget<(), Theme, Renderer>);
    assert_eq!(top(&mut listed, &mut tree, 60.0), 0.0);
    state.reveal("elm", Reveal::Start);
    let measuring = speculate();
    assert_eq!(top(&mut listed, &mut tree, 60.0), 0.0);
    drop(measuring);
    for height in [60.0, 90.0, 250.0, 60.0] {
        let most: f32 = 330.0 - height;
        let expected = most.min(130.0);
        assert_eq!(top(&mut listed, &mut tree, height), expected, "{height}");
    }
}

/// A group's heading that stays in view, and a group that is folded.
mod headings {
    use super::*;
    use crate::view::{
        ColumnWidth, Group, IntoPart, Kind, Leaf, ListState, Part as Row, Reveal, Rows, Value,
        list, measures, row, stages,
    };
    use crate::window::fixture::{Mounted, blank};

    const ROOM: Size = Size::new(340.0, 150.0);

    #[derive(Clone, Value)]
    struct Button(String, u16);

    impl<'a> Leaf<'a, String> for Button {
        fn view(&self, _: Level) -> Element<'a, String> {
            let button = blank(
                widget::Id::new(self.0.clone()),
                100.0,
                f32::from(self.1),
                Some(self.0.clone()),
            );
            if self.0.contains('-') {
                cosmic::iced::widget::mouse_area(button)
                    .on_enter("over a row".into())
                    .on_scroll(|_| "row wheel".into())
                    .into()
            } else {
                button
            }
        }
    }

    #[derive(Default)]
    struct Look {
        scroll: Option<f32>,
        tops: Vec<f32>,
        stops: Vec<(widget::Id, Rectangle)>,
        focused: Option<widget::Id>,
    }

    impl Operation for Look {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }

        fn scrollable(
            &mut self,
            _: Option<&widget::Id>,
            _: Rectangle,
            _: Rectangle,
            at: Vector,
            state: &mut dyn operation::Scrollable,
        ) {
            self.tops.push(at.y);
            if let Some(y) = self.scroll {
                state.scroll_to(AbsoluteOffset {
                    x: None,
                    y: Some(y),
                });
            }
        }

        fn custom(&mut self, _: Option<&widget::Id>, _: Rectangle, state: &mut dyn std::any::Any) {
            if let Some(all) = state.downcast_mut::<SeeAllRows>() {
                all.0 = true;
            }
        }

        fn focusable(
            &mut self,
            id: Option<&widget::Id>,
            bounds: Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if let Some(id) = id {
                self.stops.push((id.clone(), bounds));
                if state.is_focused() {
                    self.focused = Some(id.clone());
                }
            }
        }
    }

    impl Look {
        fn at(&self, name: &str) -> Rectangle {
            let found: Vec<_> = self
                .stops
                .iter()
                .filter(|(id, _)| id == &widget::Id::new(name.to_owned()))
                .collect();
            assert_eq!(found.len(), 1, "{name} in {:?}", self.stops);
            found[0].1 - Vector::new(0.0, self.tops[0])
        }
    }

    type Page<'a> = dyn Fn() -> Element<'static, String> + 'a;

    fn look(window: &mut Mounted, page: &Page<'_>, scroll: Option<f32>) -> Look {
        if scroll.is_some() {
            window.operate(
                page,
                &mut Look {
                    scroll,
                    ..Look::default()
                },
            );
        }
        for _ in 0..3 {
            window.frame(page, std::time::Instant::now());
        }
        let mut read = Look::default();
        window.operate(page, &mut read);
        read
    }

    fn group(name: &'static str, height: u16) -> Group<'static, String> {
        Group::new(Kind::RowList, name)
            .sticky_heading(Button(name.into(), height))
            .items(
                0..18,
                move |n| format!("{name}-{n}"),
                move |n| Button(format!("{name}-{n}"), 24),
            )
    }

    fn width() -> ColumnWidth {
        ColumnWidth::between(measures::RAIL, measures::SEARCH)
    }

    fn page(part: impl Into<Row<'static, String>>) -> Element<'static, String> {
        stages([] as [Row<'_, String>; 0], part.into()).into()
    }

    #[test]
    fn pushed_to_the_next_group_and_too_tall_to_stick() {
        let state = ListState::new();
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([group("ash", 50), group("oak", 51)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let at = look(&mut window, &show, Some(100.0));
        assert_eq!(at.at("ash").y, 0.0);
        let next = at.at("oak").y + at.tops[0];
        let pushed = look(&mut window, &show, Some(next - 10.0));
        assert_eq!(pushed.at("ash").y, -40.0);
        assert_eq!(pushed.at("oak").y, 10.0);
        assert_eq!(
            look(&mut window, &show, Some(next + 90.0)).at("oak").y,
            -90.0
        );
    }

    #[test]
    fn each_column_and_each_list_has_its_own_heading() {
        let mut window = Mounted::new(Size::new(660.0, ROOM.height));
        let mut left = ListState::new();
        let right = ListState::new();
        let both = || {
            page(
                list(&left, |_| String::new())
                    .groups([group("ash", 20), group("oak", 30)])
                    .in_two_columns("oak", width()),
            )
        };
        let shown = look(&mut window, &both, Some(100.0));
        assert_eq!(shown.at("ash").y, 0.0);
        assert_eq!(shown.at("oak").y, 0.0);
        assert!(shown.at("ash").x < shown.at("oak").x);
        left.reveal("ash-8", Reveal::Start);
        let beside = || {
            page(row(
                Kind::GroupSeparate,
                [(&left, "ash"), (&right, "oak")].map(|(state, name)| {
                    list(state, |_| String::new())
                        .groups([group(name, 20)])
                        .in_one_column(width())
                        .grows()
                        .named(name)
                }),
            ))
        };
        let shown = look(&mut window, &beside, None);
        assert!(shown.tops[0] > 100.0);
        assert_eq!(shown.tops[1], 0.0);
        assert_eq!(shown.at("ash").y, 0.0);
        assert_eq!(shown.at("oak").y + shown.tops[0], 0.0);

        // A root boundary does not change the owner. The outer list
        // scrolls its whole row, the inner one just its own items.
        let mut outer = ListState::new();
        let mut inner = ListState::new();
        outer.reveal("nested", Reveal::Start);
        inner.reveal("fir-7", Reveal::Start);
        let nested = || {
            let inside = list(&inner, |_| String::new())
                .groups([group("fir", 16)])
                .in_one_column(width())
                .up_to(crate::view::Extent::lines(4));
            let root = crate::view::own_root([] as [Row<'_, String>; 0], inside.named("inside"));
            let holder = Group::new(Kind::RowList, "holder")
                .sticky_heading(Button("holder".into(), 24))
                .items(["nested"], |s| *s, move |_| root.clone());
            page(
                list(&outer, |_| String::new())
                    .groups([group("ash", 20), holder, group("elm", 20)])
                    .in_one_column(width()),
            )
        };
        let shown = look(&mut window, &nested, None);
        let [inner_top, outer_top] = shown.tops[..] else {
            panic!("two scrollers")
        };
        assert!(inner_top > 100.0 && outer_top > 400.0);
        assert_eq!(shown.at("holder").y + inner_top - outer_top, 0.0);
        assert_eq!(shown.at("fir").y - outer_top, 24.0);
        assert_eq!(shown.at("fir-7").y - outer_top, 40.0);
    }

    #[test]
    fn folding_and_opening_at_the_heading_and_filtering_everything() {
        let state = ListState::new();
        let folded = Cell::new(false);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([
                        group("ash", 20),
                        group("oak", 20).folded(folded.get()),
                        group("elm", 20),
                    ])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let start = look(&mut window, &show, None).at("oak").y;
        assert_eq!(
            look(&mut window, &show, Some(start + 170.0)).at("oak").y,
            0.0
        );
        folded.set(true);
        let closed = look(&mut window, &show, None);
        assert_eq!(closed.tops[0], start);
        assert!(closed.at("elm").y < ROOM.height);
        folded.set(false);
        let again = look(&mut window, &show, None);
        assert_eq!(again.tops[0], start);
        assert_eq!(again.at("oak").y, 0.0);

        let rows = imbl::vector!["one", "two"];
        for visible in [true, false] {
            for sticky in [true, false] {
                let built = Cell::new(0);
                let heading = Button("oak".into(), 20);
                let group = Group::new(Kind::RowList, "oak");
                let group = if sticky {
                    group.sticky_heading(heading)
                } else {
                    group.heading(heading)
                };
                let group = group
                    .rows(
                        Rows::of(&rows, |n| *n).shown_by(&visible, |v, _| *v),
                        |_| {
                            built.set(built.get() + 1);
                            Button("row".into(), 24)
                        },
                    )
                    .folded(true);
                let list = list(&state, |_| String::new()).whole().groups([group]);
                let view = stages([] as [Row<'_, String>; 0], list.in_one_column(width()));
                let boxes = view.shown(&crate::test_renderer::renderer(), ROOM).boxes();
                assert_eq!(
                    boxes.iter().any(|(path, _)| path.ends_with("/oak")),
                    visible,
                    "{boxes:?}"
                );
                assert_eq!(built.get(), 0);
            }
        }
    }

    #[test]
    fn the_first_uncovered_row_keeps_its_place_when_a_heading_grows() {
        let state = ListState::new();
        let height = Cell::new(20);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([group("oak", height.get())])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let before = look(&mut window, &show, Some(143.0));
        height.set(40);
        let after = look(&mut window, &show, None);
        assert_eq!(before.at("oak-5").y - 20.0, after.at("oak-5").y - 40.0);
        assert_eq!(after.at("oak").y, 0.0);
    }

    #[test]
    fn a_search_hit_named_focus_and_an_arrow_clear_the_heading() {
        let state = RefCell::new(ListState::new());
        let show = || {
            page(
                list(&state.borrow(), |_| String::new())
                    .one_stop()
                    .groups([group("oak", 40)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        state.borrow_mut().reveal("oak-12", Reveal::Start);
        assert_eq!(look(&mut window, &show, None).at("oak-12").y, 40.0);
        state.borrow_mut().reveal("oak-11", Reveal::Nearest);
        assert_eq!(look(&mut window, &show, None).at("oak-11").y, 40.0);
        let id = widget::Id::new("oak-9");
        state
            .borrow_mut()
            .focus_in_hand("oak-9", RowFocus::Control(id.clone()));
        let focused = look(&mut window, &show, None);
        assert_eq!(focused.focused, Some(id));
        assert_eq!(focused.at("oak-9").y, 40.0);
        window.key(&show, cosmic::iced::keyboard::key::Named::ArrowUp);
        let up = look(&mut window, &show, None);
        assert_eq!(up.focused, Some(widget::Id::new("oak-8")));
        assert_eq!(up.at("oak-8").y, 40.0);
    }

    #[test]
    fn one_button_at_the_top_over_a_row() {
        let mut state = ListState::new();
        state.reveal("oak-9", Reveal::Start);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .one_stop()
                    .groups([group("oak", 40)])
                    .in_one_column(width()),
            )
        };
        let mut window = Mounted::new(ROOM);
        let shown = look(&mut window, &show, None);
        assert!(shown.tops[0] > 150.0);
        let at = shown.at("oak").center();
        assert!(shown.at("oak-8").contains(at));
        assert!(
            window
                .point(&show, shown.at("oak-9").center())
                .iter()
                .any(|m| m == "over a row")
        );
        assert!(!window.point(&show, at).iter().any(|m| m == "over a row"));
        assert_eq!(window.click(&show), ["oak"]);
        assert_eq!(look(&mut window, &show, None).tops, shown.tops);
        #[cfg(feature = "a11y")]
        {
            use iced_accessibility::accesskit::{Node, NodeId, Role};
            let _context = crate::window::Context::default().enter();
            let mut view = show();
            let mut tree = Tree::new(&view);
            let node = view.as_widget_mut().layout(
                &mut tree,
                &crate::test_renderer::renderer(),
                &layout::Limits::new(Size::ZERO, ROOM),
            );
            let nodes: Vec<(NodeId, Node)> = view
                .as_widget()
                .a11y_nodes(Layout::new(&node), &tree, mouse::Cursor::Unavailable)
                .into();
            let buttons: Vec<_> = nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Button)
                .filter_map(|(_, n)| n.bounds())
                .filter(|b| b.y1 - b.y0 == 40.0)
                .collect();
            assert_eq!(buttons.len(), 1);
            assert_eq!(buttons[0].y0, 0.0);
        }
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -8.0 },
        });
        assert!(
            !window
                .send(&show, &[wheel])
                .iter()
                .any(|m| m == "row wheel")
        );
    }

    /// A list of these groups in one column.
    fn of_groups<R>(
        state: &ListState,
        groups: impl IntoIterator<Item = Group<'static, String, R>>,
    ) -> Element<'static, String> {
        page(
            list(state, |_| String::new())
                .groups(groups)
                .in_one_column(width()),
        )
    }

    /// Words of some size, which a row and a heading are made of.
    #[derive(Clone, Value)]
    struct Words(&'static str, u16);

    impl<'a> Leaf<'a, String> for Words {
        fn view(&self, _: Level) -> Element<'a, String> {
            cosmic::iced::widget::container(cosmic::iced::widget::text(self.0))
                .height(f32::from(self.1))
                .into()
        }
    }

    // The heading is drawn over a row with words in it, and again over one with none.
    #[test]
    fn nothing_of_a_covered_row_shows_through_the_heading() {
        let drawn = |row: &'static str| {
            let mut state = ListState::new();
            state.reveal("row-9", Reveal::Start);
            let show = || {
                let group = Group::new(Kind::RowList, "oak")
                    .sticky_heading(Words("Oak", 40))
                    .items(0..18, |n| format!("row-{n}"), move |_| Words(row, 24));
                of_groups(&state, [group])
            };
            let mut window = Mounted::new(ROOM);
            look(&mut window, &show, None);
            let pixels = window.drawn(&show);
            let row = ROOM.width as usize * 4;
            (pixels[..40 * row].to_vec(), pixels[40 * row..].to_vec())
        };
        let (over_words, words) = drawn("A tree under it");
        let (over_nothing, nothing) = drawn("");
        assert!(words != nothing, "the rows have words");
        let blank = |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().all(|p| *p == pixels[..4]);
        assert!(!blank(&over_nothing), "the heading has its own");
        assert!(over_words == over_nothing, "only the heading is seen");
    }

    // The panel is painted by the application. The list is in the panel's view, and in
    // a view inside that one, which is told nothing.
    #[test]
    fn a_heading_on_a_side_panel_has_the_panels_colour() {
        use household_tones::Surface;
        let under = |is_nested: bool, said: Option<Surface>| {
            let mut state = ListState::new();
            state.reveal("row-9", Reveal::Start);
            let state = Rc::new(state);
            let show = || -> Element<'static, String> {
                let state = state.clone();
                let trees = move || {
                    let group = Group::new(Kind::RowList, "oak")
                        .sticky_heading(Words("Oak", 40))
                        .items(0..18, |n| format!("row-{n}"), |_| Words("A tree", 24));
                    let list = list(&state, |_| String::new()).groups([group]);
                    stages([] as [Row<'_, String>; 0], list.in_one_column(width()))
                };
                let view = if is_nested {
                    let inside = Inside(Rc::new(move || trees().into()));
                    stages([] as [Row<'_, String>; 0], crate::view::leaf(inside))
                } else {
                    trees()
                };
                match said {
                    Some(surface) => view.standing_on(surface).into(),
                    None => view.into(),
                }
            };
            let theme = cosmic::Theme::light();
            let mut window = Mounted::new(ROOM).under(theme.clone());
            look(&mut window, &show, None);
            let pixels = window.drawn(&show);
            // In the heading, under its words. The window itself has a side panel's
            // colour, so that the page's here can only be the heading's.
            let at = (34 * ROOM.width as usize + ROOM.width as usize / 2) * 4;
            let is = |surface| {
                let [r, g, b, _] = crate::surface::filled(surface, &theme).fill.into_rgba8();
                pixels[at..at + 3] == [r, g, b]
            };
            (is(Surface::SidePanel), is(Surface::Page))
        };
        for is_nested in [false, true] {
            assert_eq!(under(is_nested, Some(Surface::SidePanel)), (true, false));
            assert_eq!(under(is_nested, None), (false, true));
        }
    }

    /// A leaf whose native view is another view.
    #[derive(Clone)]
    struct Inside(Rc<dyn Fn() -> Element<'static, String>>);

    impl std::hash::Hash for Inside {
        fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
    }

    impl<'a> Leaf<'a, String> for Inside {
        fn view(&self, _: Level) -> Element<'a, String> {
            let shown = cosmic::iced::widget::container((self.0)());
            shown.height(ROOM.height).into()
        }
    }

    // Each time a group is the place: a link went to it, or a heading pushes another.
    #[test]
    fn the_next_group_takes_the_place_of_one_that_shows_nothing_or_went() {
        for is_gone in [false, true] {
            let mut state = ListState::new();
            let absent = Cell::new(false);
            state.reveal_group("oak");
            let show = || {
                let oak = Group::new(Kind::RowList, "oak")
                    .sticky_heading(Button("oak".into(), 20))
                    .items_where(
                        0..18,
                        |n| format!("oak-{n}"),
                        |_| !absent.get(),
                        |n| Button(format!("oak-{n}"), 24),
                    );
                let oak = (!(is_gone && absent.get())).then_some(oak);
                let groups = [Some(group("ash", 20)), oak, Some(group("elm", 20))];
                of_groups(&state, groups.into_iter().flatten())
            };
            let mut window = Mounted::new(ROOM);
            assert_eq!(look(&mut window, &show, None).at("oak").y, 0.0);
            absent.set(true);
            let without = look(&mut window, &show, None);
            assert!(without.tops[0] > 300.0, "{is_gone}");
            assert_eq!(without.at("elm").y, 0.0, "{is_gone}");
            absent.set(false);
            let again = look(&mut window, &show, None);
            let first = if is_gone { "elm" } else { "oak" };
            assert_eq!(again.at(first).y, 0.0, "{is_gone}");
        }
    }

    // A plain heading, and one too tall to stay, 5 pixels of which are above the view.
    #[test]
    fn a_heading_that_scrolls_away_stays_where_it_was_pressed() {
        let tall = ROOM.height as u16 / 3 + 10;
        for (sticky, height) in [(false, 20), (true, tall)] {
            let state = ListState::new();
            let folded = Cell::new(false);
            let show = || {
                let oak = group("oak", height);
                let heading = Button("oak".into(), height);
                let oak = if sticky { oak } else { oak.heading(heading) };
                let groups = [group("ash", 20), oak.folded(folded.get()), group("elm", 20)];
                of_groups(&state, groups)
            };
            let mut window = Mounted::new(ROOM);
            let start = look(&mut window, &show, None).at("oak").y;
            let before = look(&mut window, &show, Some(start + 5.0));
            assert_eq!(before.at("oak").y, -5.0);
            for fold in [true, false] {
                folded.set(fold);
                let now = look(&mut window, &show, None);
                assert_eq!(now.at("oak").y, -5.0, "{height} {fold}");
            }
        }
    }

    // The heading pressed is in the second column, and the place is in the first.
    #[test]
    fn folding_in_the_second_column_keeps_its_heading() {
        let state = ListState::new();
        let folded = Cell::new(false);
        let show = || {
            page(
                list(&state, |_| String::new())
                    .groups([
                        group("ash", 20),
                        group("oak", 20).folded(folded.get()),
                        group("elm", 20),
                    ])
                    .in_two_columns("oak", width()),
            )
        };
        let mut window = Mounted::new(Size::new(660.0, ROOM.height));
        let before = look(&mut window, &show, Some(100.0));
        assert_eq!(before.at("oak").y, 0.0);
        folded.set(true);
        assert_eq!(look(&mut window, &show, None).at("oak").y, 0.0);
    }

    #[test]
    fn rows_added_above_leave_what_is_read_under_the_heading() {
        let state = ListState::new();
        let first = Cell::new(5);
        let show = || {
            let oak = Group::new(Kind::RowList, "oak")
                .sticky_heading(Button("oak".into(), 30))
                .items(
                    first.get()..30,
                    |n| format!("oak-{n}"),
                    |n| Button(format!("oak-{n}"), 24),
                );
            of_groups(&state, [oak])
        };
        let mut window = Mounted::new(ROOM);
        let before = look(&mut window, &show, Some(143.0));
        first.set(0);
        let after = look(&mut window, &show, None);
        assert!(after.tops[0] > before.tops[0]);
        assert_eq!(after.at("oak-12").y, before.at("oak-12").y);
        assert_eq!(after.at("oak").y, 0.0);
    }

    // What is above the list scrolls away first. Then the heading stays at the top of the
    // page, and a jump to the start goes back to the list and not to the page's top.
    #[test]
    fn a_heading_stays_in_a_page_that_scrolls_whole() {
        let state = RefCell::new(ListState::new());
        let title = Cell::new(60);
        let show = || {
            let groups = [group("ash", 20), group("oak", 20)];
            let list = list(&state.borrow(), |_| String::new()).groups(groups);
            page(list.in_a_page(width(), |list| {
                let title = Button("title".into(), title.get()).into_part();
                crate::view::column(Kind::RowList, [title, list])
            }))
        };
        let mut window = Mounted::new(ROOM);
        let start = look(&mut window, &show, None).at("ash").y;
        assert!(start >= 60.0);
        assert_eq!(
            look(&mut window, &show, Some(30.0)).at("ash").y,
            start - 30.0
        );
        assert_eq!(look(&mut window, &show, Some(200.0)).at("ash").y, 0.0);
        state.borrow_mut().to_start();
        assert_eq!(look(&mut window, &show, None).at("ash").y, 0.0);
        title.set(90);
        assert_eq!(look(&mut window, &show, None).at("ash").y, 0.0);
    }

    // A name that is being changed in a row of the group: the box lets go of the
    // keyboard at a press on the heading over its rows, as at one anywhere else. The
    // wheel over the heading is no row's.
    #[test]
    fn a_press_on_the_heading_ends_what_is_typed_in_a_row() {
        use cosmic::iced::touch;
        let typed: crate::ShortTextBox = crate::ShortTextBox::starting_with("Oak");
        let typed: &'static _ = Box::leak(Box::new(typed));
        let mut state = ListState::new();
        state.reveal("oak-9", Reveal::Start);
        let show = || {
            let group = Group::new(Kind::RowList, "oak")
                .sticky_heading(Button("oak".into(), 40))
                .items(
                    0..18,
                    |n| format!("oak-{n}"),
                    |n| {
                        if n == 10 {
                            crate::view::TextEntry::new(typed, |_| "typed".to_owned())
                                .called("Name")
                        } else {
                            Button(format!("oak-{n}"), 24).into_part()
                        }
                    },
                );
            of_groups(&state, [group])
        };
        for by_finger in [false, true] {
            let mut window = Mounted::new(ROOM);
            let shown = look(&mut window, &show, None);
            let heading = shown.at("oak").center();
            assert!(shown.at("oak-8").contains(heading), "a row is under it");
            let row = shown.at("oak-9");
            let entry = Point::new(row.center_x(), row.y + row.height + 16.0);
            window.point(&show, entry);
            window.click(&show);
            let types = |window: &mut Mounted| {
                window.send(&show, &[crate::window::fixture::typing('a')]) == ["typed"]
            };
            assert!(types(&mut window));
            let sent = if by_finger {
                let id = touch::Finger(1);
                let position = heading;
                let mut sent = window.finger(&show, touch::Event::FingerPressed { id, position });
                sent.extend(window.finger(&show, touch::Event::FingerLifted { id, position }));
                sent
            } else {
                window.point(&show, heading);
                window.click(&show)
            };
            assert_eq!(sent, ["oak"], "the heading's press and no row's");
            assert!(!types(&mut window), "by a finger: {by_finger}");
        }
    }

    // The heading is words and takes no press. The row under it takes none either, by the
    // mouse or by a finger.
    #[test]
    fn a_row_under_the_heading_is_not_pressed_through_it() {
        use cosmic::iced::touch;
        let mut state = ListState::new();
        state.reveal("oak-9", Reveal::Start);
        let show = || {
            let group = Group::new(Kind::RowList, "oak")
                .sticky_heading(Words("Oak", 40))
                .items(
                    0..18,
                    |n| format!("oak-{n}"),
                    |n| Button(format!("oak-{n}"), 24),
                );
            of_groups(&state, [group])
        };
        let mut window = Mounted::new(ROOM);
        let shown = look(&mut window, &show, None);
        let mut press = |at: Point| {
            let (id, position) = (touch::Finger(1), at);
            let mut sent = window.finger(&show, touch::Event::FingerPressed { id, position });
            sent.extend(window.finger(&show, touch::Event::FingerLifted { id, position }));
            window.point(&show, at);
            sent.extend(window.click(&show));
            sent
        };
        assert_eq!(press(shown.at("oak-9").center()), ["oak-9", "oak-9"]);
        let covered = shown.at("oak-8").center();
        assert!((0.0..40.0).contains(&covered.y));
        assert_eq!(press(covered), [] as [&str; 0]);
    }

    // Folded by Enter on its heading: the focus stays there, and the heading too. The
    // row that was in hand before gives its turn on, but not the keyboard.
    #[test]
    fn folding_by_the_keyboard_leaves_the_focus_on_the_heading() {
        use cosmic::iced::keyboard::key::Named;
        for last in [false, true] {
            let mut state = ListState::new();
            state.reveal("oak-9", Reveal::Start);
            let state = RefCell::new(state);
            let folded = Cell::new(false);
            let show = || {
                let oak = group("oak", 20).folded(folded.get());
                let elm = (!last).then(|| group("elm", 20));
                page(
                    list(&state.borrow(), |_| String::new())
                        .one_stop()
                        .groups([group("ash", 20), oak].into_iter().chain(elm))
                        .in_one_column(width()),
                )
            };
            let mut window = Mounted::new(ROOM);
            look(&mut window, &show, None);
            state.borrow_mut().focus_in_hand("oak-9", RowFocus::Row);
            let in_row = look(&mut window, &show, None);
            assert_eq!(in_row.focused, Some(widget::Id::new("oak-9")));
            let heading = widget::Id::new("oak");
            window.operate(
                &show,
                &mut operation::focusable::focus::<()>(heading.clone()),
            );
            let before = look(&mut window, &show, None);
            assert_eq!(before.focused, Some(heading.clone()));
            assert_eq!(before.at("oak").y, 0.0);
            assert_eq!(window.key(&show, Named::Enter), ["oak"]);
            folded.set(true);
            let after = look(&mut window, &show, None);
            assert_eq!(after.focused, Some(heading), "last: {last}");
            if !last {
                assert_eq!(after.at("oak").y, 0.0);
            }
            assert!(ROOM.height > after.at("oak").y);
        }
    }
}
