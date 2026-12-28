// SPDX-License-Identifier: GPL-3.0-only

//! The view layer's gates: a leaf is a value, and its answers are kept by
//! value (`view.rs`, `layout_answers.rs`).
//!
//! **Counts** are the performance gate, as in `layout_answers_tests.rs`:
//! exact numbers of builds, with the arithmetic in each comment. Times are
//! printed by one ignored test and asserted nowhere.

use super::*;
use crate::button::Button;
use crate::layout::{
    Child, KEPT_FOR, OwnStage, ResponsiveLevels, Stage, column_child, drop_kept, kept_len,
    own_root, row_child, scroll_child, stages,
};
use crate::test_renderer::renderer;
use crate::text_style::interface_font;
use crate::text_style::tests::{WithFont, WithMonospace};
use cosmic::iced::advanced::Widget;
use cosmic::iced::{Font, Length};
use cosmic::{Theme, widget};
use std::cell::Cell;

thread_local! {
    /// The time spent in leaves' `view` on this thread, for the measurement.
    static DRAWING: Cell<std::time::Duration> = const { Cell::new(std::time::Duration::ZERO) };
}

/// A renderer at another size than the tests' 14 px, in the default font.
pub(super) fn renderer_at(size: f32) -> Renderer {
    renderer_with(Font::default(), size)
}

/// A renderer whose default font is `font`, at `size`: the one maker's
/// (`test_fonts::renderer_with`, which pins the test fonts first), or the
/// test fails here.
pub(super) fn renderer_with(font: Font, size: f32) -> Renderer {
    crate::test_fonts::renderer_with(font, size).expect("a headless tiny-skia renderer")
}

const GAP: f32 = 8.0;

/// A leaf whose builds are counted. The count is not part of its value.
struct Counted<L>(L, Rc<Cell<usize>>);

impl<L: Hash> Hash for Counted<L> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<'a, L: Leaf<'a, ()>> Leaf<'a, ()> for Counted<L> {
    fn view(&self, form: Level) -> Element<'a, ()> {
        self.1.set(self.1.get() + 1);
        let started = std::time::Instant::now();
        let element = self.0.view(form);
        DRAWING.with(|drawing| drawing.set(drawing.get() + started.elapsed()));
        element
    }
    fn forms(&self) -> &'static [Level] {
        self.0.forms()
    }
    fn width(&self) -> Width {
        self.0.width()
    }
}

/// A button as a leaf: its label, and what it sends. Generic over the
/// message, as a shared component is.
#[derive(Value)]
struct Press<M = ()> {
    label: String,
    on_press: On<M>,
}

impl<'a, M: Clone + 'a> Leaf<'a, M> for Press<M> {
    fn view(&self, _: Level) -> Element<'a, M> {
        let button = Button::secondary(self.label.clone());
        match self.on_press.get() {
            Some(message) => button.on_press(message).into(),
            None => button.into(),
        }
    }
}

/// The pages of the combined experiment (`try-combined.md`), written with
/// leaves that are values.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    /// Rows are compositions in the root's own tree.
    Flat,
    /// Each row is an own root of three stages.
    Nested,
    /// As `Nested`, with the column of rows in an own root of two stages.
    TwiceNested,
    /// The rows are native widgets inside one scroller that grows, beside
    /// a fixed side list.
    Scroller,
    /// As `Scroller`, and each row is an own root of three stages.
    ScrollerOfLists,
}

/// What a page shows: how many rows, and for each row the text its label
/// and its control carry (`same` gives every row the same two values).
#[derive(Clone)]
struct Shown {
    rows: usize,
    /// Rows whose label has changed.
    changed: Vec<usize>,
    same: bool,
}

impl Shown {
    fn rows(rows: usize) -> Self {
        Self {
            rows,
            changed: Vec::new(),
            same: false,
        }
    }
}

fn label(shown: &Shown, built: &Rc<Cell<usize>>, row: usize) -> Child<'static, ()> {
    let row = if shown.same { 0 } else { row };
    let end = if shown.changed.contains(&row) {
        "."
    } else {
        ""
    };
    leaf(Counted(
        Label::new(format!("Row {row:03}: show the reading column here{end}")),
        built.clone(),
    ))
    .into()
}

fn control(shown: &Shown, built: &Rc<Cell<usize>>, row: usize) -> Child<'static, ()> {
    let row = if shown.same { 0 } else { row };
    leaf(Counted(
        Press {
            label: format!("Change {row}"),
            on_press: On::message(()),
        },
        built.clone(),
    ))
    .into()
}

fn row(page: Page, shown: &Shown, built: &Rc<Cell<usize>>, at: usize) -> Child<'static, ()> {
    let label = || label(shown, built, at);
    let control = || control(shown, built, at);
    match page {
        Page::Flat | Page::Scroller => row_child(vec![label(), control()], GAP),
        Page::Nested | Page::TwiceNested | Page::ScrollerOfLists => own_root(
            vec![
                OwnStage::given(row_child(vec![label(), control()], GAP)),
                OwnStage::given(column_child(vec![label(), control()], GAP)),
            ],
            OwnStage::given(column_child(vec![label(), control()], GAP)),
        ),
    }
}

fn page(page: Page, shown: &Shown, built: &Rc<Cell<usize>>) -> ResponsiveLevels<'static, ()> {
    if matches!(page, Page::Scroller | Page::ScrollerOfLists) {
        let stage = |level| {
            let (shown, built) = (shown.clone(), built.clone());
            let scroller = scroll_child(
                move |level| {
                    let rows = (0..shown.rows)
                        .map(|at| row(page, &shown, &built, at).view(level))
                        .collect::<Vec<_>>();
                    cosmic::iced::widget::scrollable(
                        widget::Column::from_vec(rows)
                            .spacing(GAP)
                            .width(Length::Fill),
                    )
                    .height(Length::Fill)
                    .into()
                },
                Size::new(300.0, 80.0),
            )
            .grow(1.0)
            .grow_height(1.0);
            let side = crate::layout::child(|_| widget::Space::new().width(200).height(300).into())
                .weight(0.0);
            Stage::new(level, row_child(vec![side, scroller], GAP))
        };
        return stages(Level::ALL.into_iter().map(stage).collect()).height(Length::Fill);
    }
    let mut content: Vec<_> = (0..shown.rows)
        .map(|at| row(page, shown, built, at))
        .collect();
    if page == Page::TwiceNested {
        let column = column_child(content, GAP);
        content = vec![own_root(
            vec![OwnStage::at(Level::Preferred, column.clone())],
            OwnStage::at(Level::Mild, column),
        )];
    }
    stages(
        Level::ALL
            .into_iter()
            .map(|level| Stage::new(level, column_child(content.clone(), GAP)))
            .collect(),
    )
}

/// Build `which` as an app's view does and lay it out once in `width`:
/// the number of leaf builds, and the stage chosen.
fn pass(which: Page, shown: &Shown, width: f32, renderer: &Renderer) -> (usize, Option<usize>) {
    let built = Rc::new(Cell::new(0));
    let mut widget = page(which, shown, &built);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    widget.layout(
        &mut tree,
        renderer,
        &native::Limits::new(Size::ZERO, Size::new(width, 4000.0)),
    );
    if let Some(Err(error)) = widget.selection() {
        eprintln!("{which:?} in {width}: {error:?}");
    }
    let stage = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.stage_index);
    (built.get(), stage)
}

/// The gate for one page with `rows` rows of two leaves each, all of
/// different values, in a room `width` wide.
///
/// - First pass, nothing kept: each leaf is asked its size in unbounded
///   room and its height at the width it is given, and built to be shown:
///   3 builds per leaf.
/// - The view is built again with the same values and laid out again: both
///   questions of every leaf have kept answers: 1 build per leaf.
/// - One row's label changes: that label's two questions are put again, and
///   nothing else is asked: 1 build per leaf, and 2.
/// - Back to the first values within a few passes: the answers are still
///   kept: 1 build per leaf.
fn gate(which: Page, rows: usize, width: f32) {
    let renderer = renderer();
    drop_kept();
    let leaves = rows * 2;
    let shown = Shown::rows(rows);
    let (first, stage) = pass(which, &shown, width, &renderer);
    assert!(stage.is_some(), "{which:?}: no stage fits {width}");
    assert_eq!(first, 3 * leaves, "{which:?}, first pass, {leaves} leaves");
    let (unchanged, again) = pass(which, &shown, width, &renderer);
    assert_eq!(again, stage);
    assert_eq!(unchanged, leaves, "{which:?}, nothing changed");
    let mut changed = shown.clone();
    changed.changed.push(rows / 2);
    let (one_changed, again) = pass(which, &changed, width, &renderer);
    assert_eq!(again, stage);
    assert_eq!(one_changed, leaves + 2, "{which:?}, one label changed");
    let (back, _) = pass(which, &shown, width, &renderer);
    assert_eq!(back, leaves, "{which:?}, back to the first values");
}

#[test]
fn a_flat_page_builds_each_leaf_three_times_and_then_once() {
    gate(Page::Flat, 3, 800.0);
}

#[test]
fn rows_as_own_roots_build_each_leaf_three_times_and_then_once() {
    // Wide: every row in its first stage. Narrow: the label is at its
    // floor and the button does not fit beside it, so every row is a column.
    gate(Page::Nested, 3, 800.0);
    gate(Page::Nested, 3, 200.0);
}

#[test]
fn own_roots_in_an_own_root_build_each_leaf_three_times_and_then_once() {
    gate(Page::TwiceNested, 3, 800.0);
}

#[test]
fn sixty_rows_build_each_leaf_three_times_and_then_once() {
    gate(Page::Flat, 60, 800.0);
    gate(Page::Nested, 60, 800.0);
}

#[test]
fn rows_in_a_scroller_build_each_leaf_three_times_and_then_once() {
    gate(Page::Scroller, 3, 800.0);
}

#[test]
fn own_roots_in_a_scroller_build_each_leaf_three_times_and_then_once() {
    gate(Page::ScrollerOfLists, 3, 800.0);
}

// Two rows with the same label and the same control: four leaves of two
// values. Each value's two questions are put once: 2 × 2 = 4 builds, and 4
// more to show the four leaves: 8, where four different values cost 12.
#[test]
fn two_rows_with_the_same_values_share_their_answers() {
    let renderer = renderer();
    drop_kept();
    let shown = Shown {
        same: true,
        ..Shown::rows(2)
    };
    assert_eq!(pass(Page::Flat, &shown, 800.0, &renderer).0, 2 * 2 + 4);
    assert_eq!(kept_len(), 4);
    assert_eq!(pass(Page::Flat, &shown, 800.0, &renderer).0, 4);
}

// A leaf with one form is asked once for every level: a list of four
// stages, one per level, of which only the last fits (the others hold a
// part too wide for the room). The leaf is measured in each of the four,
// planned in the last and shown: 2 questions and 1, as in a list of one.
// A leaf that changes form at Strong is measured in two forms: one more.
#[test]
fn a_leaf_is_asked_once_for_each_form_and_not_for_each_level() {
    #[derive(Hash)]
    struct Compacts(&'static str);
    impl<'a> Leaf<'a, ()> for Compacts {
        fn view(&self, form: Level) -> Element<'a, ()> {
            let width = if form >= Level::Strong { 40 } else { 120 };
            widget::Space::new().width(width).height(20).into()
        }
        fn forms(&self) -> &'static [Level] {
            &[Level::Preferred, Level::Strong]
        }
    }
    let renderer = renderer();
    let lay_out = |make: &dyn Fn(&Rc<Cell<usize>>) -> Child<'static, ()>| {
        drop_kept();
        let built = Rc::new(Cell::new(0));
        let mut widget = stages(
            Level::ALL
                .into_iter()
                .map(|level| {
                    let mut parts = vec![make(&built)];
                    if level != Level::AllPermitted {
                        parts.push(crate::layout::child(|_| {
                            widget::Space::new().width(900).height(1).into()
                        }));
                    }
                    Stage::new(level, column_child(parts, GAP))
                })
                .collect(),
        );
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        widget.layout(
            &mut tree,
            &renderer,
            &native::Limits::new(Size::ZERO, Size::new(500.0, 4000.0)),
        );
        let stage = widget
            .selection()
            .and_then(|selection| selection.as_ref().ok())
            .map(|selected| selected.stage_index);
        assert_eq!(stage, Some(3));
        built.get()
    };
    let one_form = lay_out(&|built| leaf(Counted(Label::new("One form"), built.clone())).into());
    assert_eq!(one_form, 2 + 1);
    let two_forms = lay_out(&|built| leaf(Counted(Compacts("two"), built.clone())).into());
    assert_eq!(two_forms, 3 + 1);
}

/// One label with a description, laid out alone in 300: its height, and
/// how many times it was built.
fn described(renderer: &Renderer) -> (f32, usize) {
    let built = Rc::new(Cell::new(0));
    let label = leaf(Counted(
        Label::new("Reading column").description("How wide the text of a conversation is."),
        built.clone(),
    ));
    let mut widget = stages(vec![Stage::new(Level::Preferred, label.into())]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    widget.layout(
        &mut tree,
        renderer,
        &native::Limits::new(Size::ZERO, Size::new(300.0, 4000.0)),
    );
    let height = widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.geometry.size.height);
    (height.expect("the label fits"), built.get())
}

// The scrolling list keeps its items' extents under the surroundings a
// leaf's answer is kept under, the interface size among them
// (`scroll_list_geometry.rs`, `set_cross`). Here a list of labels with a
// description, whose height follows the interface size, has items laid out
// at its start and, once item 700 is revealed, round that. Laid out again
// at another interface size, the items now out of view are no longer held
// to be as high as they were measured, and the ones in view are as high as
// a label is at that size. The list is given no metrics of its own, so the
// surroundings are all that tells it of the change.
#[test]
fn a_lists_extents_do_not_outlast_the_interface_size() {
    use crate::scroll_list::{
        Estimate, EstimateClass, ItemSpec, ListChild, ListState, Reveal, scroll_list,
    };
    use crate::text_style::tests::WithInterfaceSize;
    let renderer = renderer();
    let mut state: ListState<u64> = ListState::new();
    fn list(state: &ListState<u64>) -> Element<'_, ()> {
        let spec = |i: usize| ItemSpec {
            key: i as u64,
            revision: 1,
            class: EstimateClass(0),
            gap: 0.0,
            shown: true,
            navigable: true,
        };
        let label = |_| {
            let label = Label::new("Reading column").description("How wide the text is.");
            ListChild::new(<Label<'_> as Leaf<'_, ()>>::view(&label, Level::Preferred))
        };
        scroll_list(state)
            .virtualised(true)
            .items(1, 1000, spec, |_| Estimate::Fixed { ems: 2.0 }, label)
            .on_action(|_| ())
            .into()
    }
    let mut cache = cosmic::iced::runtime::user_interface::Cache::default();
    let mut show = |state: &mut ListState<u64>, renderer: &mut Renderer| {
        use cosmic::iced::runtime::user_interface::UserInterface;
        let mut reported = Vec::new();
        let mut ui = UserInterface::build(
            list(state),
            Size::new(600.0, 500.0),
            std::mem::take(&mut cache),
            renderer,
        );
        let _ = ui.update(
            &[cosmic::iced::Event::Window(
                cosmic::iced::window::Event::RedrawRequested(std::time::Instant::now()),
            )],
            cosmic::iced::mouse::Cursor::Unavailable,
            renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut reported,
        );
        cache = ui.into_cache();
    };
    let high = |state: &ListState<u64>, key: u64| {
        state.start_of(key + 1).expect("the next item") - state.start_of(key).expect("the item")
    };
    let mut renderer = renderer;
    let label_at = |size| {
        let _size = WithInterfaceSize::set(size);
        drop_kept();
        described(&self::renderer()).0
    };
    let (small, large) = (
        label_at(InterfaceSize::Fourteen),
        label_at(InterfaceSize::Eighteen),
    );
    assert!(small < large, "{small} {large}");

    let _size = WithInterfaceSize::set(InterfaceSize::Fourteen);
    show(&mut state, &mut renderer);
    assert_eq!(high(&state, 0), small);
    drop(
        state
            .reveal::<()>(700, Reveal::Start { margin: 0.0 })
            .expect("item 700 is in the list"),
    );
    show(&mut state, &mut renderer);
    show(&mut state, &mut renderer);
    let before = state.measured_keys();
    assert!(before.contains(&0) && before.contains(&700), "{before:?}");
    assert_eq!(high(&state, 700), small);

    drop(_size);
    let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
    show(&mut state, &mut renderer);
    let after = state.measured_keys();
    assert!(after.contains(&700), "in view, it is laid out again");
    assert_eq!(high(&state, 700), large);
    assert!(!after.contains(&0), "out of view, its extent is forgotten");
    assert_eq!(high(&state, 0), 30.0, "and it is the caller's estimate");
}

// So is the interface size, which a label's two texts follow: laid out
// after it changed, the same value is asked again, and is the two lines
// of its styles and the gap between them at that size.
#[test]
fn a_kept_answer_does_not_outlast_the_interface_size() {
    use crate::text_style::tests::WithInterfaceSize;
    let renderer = renderer();
    let two_lines =
        || TextStyle::Interface.line() + crate::spacing::SPACE_XXXS + TextStyle::Caption.line();
    drop_kept();
    let at_14 = two_lines();
    assert_eq!(described(&renderer), (at_14, 3));
    assert_eq!(described(&renderer), (at_14, 1));
    {
        let _size = WithInterfaceSize::set(InterfaceSize::Eighteen);
        let at_18 = two_lines();
        assert!(at_18 > at_14, "{at_18} {at_14}");
        assert_eq!(described(&renderer), (at_18, 3));
        assert_eq!(described(&renderer), (at_18, 1));
    }
    assert_eq!(described(&renderer), (at_14, 3));
}

// A label's text is in the Interface style and its description in the
// Caption style: each is as wide as its style says its words are, which
// they are in no other style (the emphasised ones are wider, and the two
// sizes differ).
#[test]
fn a_labels_two_texts_are_in_their_styles() {
    let renderer = renderer();
    let wide = |label: Label<'static>| {
        layout::measure_element_in(
            || <Label<'_> as Leaf<'_, ()>>::view(&label, Level::Preferred),
            &renderer,
            Size::INFINITE,
            true,
        )
        .width
    };
    let (text, description) = ("Reading column", "How wide the text of a conversation is.");
    let own = TextStyle::Interface.width_of(text);
    assert_eq!(wide(Label::new(text)), own);
    assert_eq!(wide(Label::new(text).one_line()), own);
    for other in [TextStyle::InterfaceEmphasised, TextStyle::Caption] {
        assert_ne!(other.width_of(text), own, "{other:?}");
    }
    // The description is the wider of the two here, so the label is as
    // wide as it.
    let under = TextStyle::Caption.width_of(description);
    assert!(under > own, "{under} {own}");
    assert_eq!(wide(Label::new(text).description(description)), under);
    for other in [TextStyle::CaptionEmphasised, TextStyle::Interface] {
        assert_ne!(other.width_of(description), under, "{other:?}");
    }
}

/// A line of text that names no size, as an application's own text may:
/// it is set at the renderer's text size, on a line 1.4 times as high. With
/// the tests' renderer that is 14 on 19.6, a height that is not a whole
/// number.
#[derive(Clone, Value)]
pub(super) struct Unsized(pub(super) String);

impl<'a, M: 'a> Leaf<'a, M> for Unsized {
    fn view(&self, _: Level) -> Element<'a, M> {
        widget::text(self.0.clone()).into()
    }
}

// So is the renderer's text size, which a text that names no size is set
// at. The interface size is not it: a label is as high with either
// renderer.
#[test]
fn a_kept_answer_does_not_outlast_the_renderers_text_size() {
    let (small, large) = (renderer_at(14.0), renderer_at(28.0));
    let unsized_line = |renderer: &Renderer| {
        let built = Rc::new(Cell::new(0));
        let line = leaf(Counted(Unsized("Reading column".to_owned()), built.clone()));
        let mut widget = stages(vec![Stage::new(Level::Preferred, line.into())]);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        widget.layout(
            &mut tree,
            renderer,
            &native::Limits::new(Size::ZERO, Size::new(300.0, 4000.0)),
        );
        let height = widget
            .selection()
            .and_then(|selection| selection.as_ref().ok())
            .map(|selected| selected.geometry.size.height);
        (height.expect("the line fits"), built.get())
    };
    drop_kept();
    let (at_small, built) = unsized_line(&small);
    assert_eq!(built, 3);
    let (at_large, built) = unsized_line(&large);
    assert_eq!(built, 3);
    assert_eq!(at_large, 2.0 * at_small);
    assert_eq!(unsized_line(&large), (at_large, 1));
    assert_eq!(unsized_line(&small), (at_small, 3));

    drop_kept();
    let (label_at_small, _) = described(&small);
    drop_kept();
    assert_eq!(described(&large).0, label_at_small);
}

// The renderer's font: an answer kept with one renderer is not used with
// a renderer whose default font is another. The label is built three
// times where nothing is kept and once where its answer is.
#[test]
fn a_kept_answer_does_not_outlast_the_renderers_font() {
    let bold = Font {
        weight: cosmic::iced::font::Weight::Bold,
        ..Font::default()
    };
    let (regular, bold) = (
        renderer_with(Font::default(), 14.0),
        renderer_with(bold, 14.0),
    );
    drop_kept();
    assert_eq!(described(&regular).1, 3);
    assert_eq!(described(&regular).1, 1);
    assert_eq!(described(&bold).1, 3);
    assert_eq!(described(&bold).1, 1);
    assert_eq!(described(&regular).1, 3);
}

// The monospace font, which the desktop's settings change while an app
// runs, as they change the interface font.
#[test]
fn a_kept_answer_does_not_outlast_the_monospace_font() {
    let renderer = renderer();
    drop_kept();
    assert_eq!(described(&renderer).1, 3);
    assert_eq!(described(&renderer).1, 1);
    let _font = WithMonospace::set(Font {
        weight: cosmic::iced::font::Weight::Bold,
        ..Font::MONOSPACE
    });
    assert_eq!(described(&renderer).1, 3);
    assert_eq!(described(&renderer).1, 1);
}

/// A line of text in the interface font, as the toolkit's text is.
#[derive(Clone, Value)]
struct Line(&'static str);

impl<'a, M: 'a> Leaf<'a, M> for Line {
    #[expect(
        clippy::disallowed_methods,
        reason = "the toolkit's text as it is, with a font and no size or line: what the test is of"
    )]
    fn view(&self, _: Level) -> Element<'a, M> {
        widget::text(self.0).font(interface_font()).into()
    }
}

// So is the interface font, which the toolkit reads from its configuration
// and the desktop's settings change while an app runs. With one widget
// tree kept, a view laid out after the font changed has the new sizes,
// and is not refused for disagreeing with sizes kept from the old font.
#[test]
fn a_kept_answer_does_not_outlast_the_interface_font() {
    let renderer = renderer();
    let page = || -> ResponsiveLevels<'static, ()> {
        stages(vec![Stage::new(
            Level::Preferred,
            crate::view::row(
                Kind::GroupRelated,
                [Line("Show the reading column").fixed()],
            )
            .into(),
        )])
    };
    let width = |widget: &ResponsiveLevels<'static, ()>| {
        widget
            .selection()
            .and_then(|selection| selection.as_ref().ok())
            .map(|selected| selected.geometry.size.width)
    };
    let alone = |font| {
        let _font = WithFont::set(font);
        drop_kept();
        let mut widget = page();
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        widget.layout(
            &mut tree,
            &renderer,
            &native::Limits::new(Size::ZERO, Size::new(900.0, 400.0)),
        );
        width(&widget)
    };
    let bold = cosmic::iced::Font {
        weight: cosmic::iced::font::Weight::Bold,
        ..cosmic::iced::Font::default()
    };
    let (regular_wide, bold_wide) = (alone(cosmic::iced::Font::default()), alone(bold));
    assert!(
        regular_wide.is_some() && bold_wide > regular_wide,
        "{regular_wide:?} {bold_wide:?}"
    );

    // One tree, the font changed between two passes.
    drop_kept();
    let mut widget = page();
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    let mut pass = |font| {
        let _font = WithFont::set(font);
        widget = page();
        tree.diff(&mut widget as &mut dyn Widget<(), Theme, Renderer>);
        widget.layout(
            &mut tree,
            &renderer,
            &native::Limits::new(Size::ZERO, Size::new(900.0, 400.0)),
        );
        width(&widget)
    };
    assert_eq!(pass(cosmic::iced::Font::default()), regular_wide);
    assert_eq!(pass(bold), bold_wide);
    assert_eq!(pass(bold), bold_wide);
    assert_eq!(pass(cosmic::iced::Font::default()), regular_wide);

    // A length in text units is measured again for it too. (Open Sans's
    // digits are as wide in bold, so the count is what shows it.)
    let measured = |font| {
        let _font = WithFont::set(font);
        let before = crate::text_style::WIDTHS_MEASURED.get();
        let _ = Extent::characters(10).pixels();
        crate::text_style::WIDTHS_MEASURED.get() - before
    };
    let _ = measured(cosmic::iced::Font::default());
    assert_eq!(measured(cosmic::iced::Font::default()), 0);
    assert_eq!(measured(bold), 1);
    assert_eq!(measured(bold), 0);
}

// The store is bounded: an answer that no pass has used for `IDLE` passes
// is dropped at the next sweep, so the store holds no more than the last
// `KEPT_FOR` passes used. Here every pass shows one label with a text no
// pass showed before: 2 answers a pass, 4,000 in all, of which at most
// 2 × KEPT_FOR are kept at any time.
#[test]
fn many_passes_over_changing_values_do_not_grow_the_store() {
    let renderer = renderer();
    drop_kept();
    let bound = 2 * KEPT_FOR as usize;
    let mut most = 0;
    for step in 0..2000 {
        let label = leaf(Label::new(format!("Step {step}")));
        let mut widget: ResponsiveLevels<'static, ()> =
            stages(vec![Stage::new(Level::Preferred, label.into())]);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        widget.layout(
            &mut tree,
            &renderer,
            &native::Limits::new(Size::ZERO, Size::new(300.0, 4000.0)),
        );
        most = most.max(kept_len());
    }
    assert!(most <= bound, "{most} answers kept, above {bound}");
    // And it does keep: the last passes' answers are there.
    assert!(kept_len() >= 2);
}

// What a leaf sends is not part of its value; whether it sends is.
#[test]
fn a_message_is_not_part_of_the_value() {
    let hash = |leaf: &Press| value_of::<(), _>(leaf).hash;
    let press = |label: &str, on_press| Press {
        label: label.into(),
        on_press,
    };
    #[derive(Hash)]
    struct Other(String, On<()>);
    impl<'a> Leaf<'a, ()> for Other {
        fn view(&self, _: Level) -> Element<'a, ()> {
            widget::Space::new().into()
        }
    }
    assert_eq!(
        hash(&press("Send", On::message(()))),
        hash(&press("Send", On::message(())))
    );
    assert_ne!(
        hash(&press("Send", On::message(()))),
        hash(&press("Send", On::nothing()))
    );
    assert_ne!(
        hash(&press("Send", On::message(()))),
        hash(&press("Sent", On::message(())))
    );
    // Equal data in another type is another value.
    assert_ne!(
        hash(&press("Send", On::message(()))),
        value_of::<(), _>(&Other("Send".into(), On::message(()))).hash
    );
    // Two messages of a type that is not hashable at all.
    struct Opaque;
    let mut one = TwoHashers(Default::default(), Default::default());
    let mut two = TwoHashers(Default::default(), Default::default());
    On::message(Opaque).hash(&mut one);
    On::message(Opaque).hash(&mut two);
    assert_eq!(one.finish(), two.finish());
}

// The check a leaf must pass.

#[test]
fn the_label_is_a_function_of_its_value() {
    let renderer = renderer();
    for label in [
        Label::new("Reading column"),
        Label::new("Reading column").description("How wide the text of a conversation is."),
        Label::new("Reading column").description(""),
        Label::new(""),
        Label::new("A long label that wraps onto more than one line when the room is narrow"),
    ] {
        assert_eq!(check::<(), _>(&label, &renderer), [], "{label:?}");
    }
    // An empty description is none.
    assert_eq!(
        value_of::<(), _>(&Label::new("a").description("")).hash,
        value_of::<(), _>(&Label::new("a")).hash
    );
}

#[test]
fn the_check_reports_a_leaf_that_is_not_a_function_of_its_value() {
    let renderer = renderer();

    // Reads something outside its value: a counter that every build moves.
    struct Drifting(Rc<Cell<f32>>);
    impl Hash for Drifting {
        fn hash<H: Hasher>(&self, _: &mut H) {}
    }
    impl<'a> Leaf<'a, ()> for Drifting {
        fn view(&self, _: Level) -> Element<'a, ()> {
            self.0.set(self.0.get() + 1.0);
            widget::Space::new().width(100).height(self.0.get()).into()
        }
    }
    let found = check(&Drifting(Rc::new(Cell::new(10.0))), &renderer);
    assert!(
        found
            .iter()
            .any(|difference| matches!(difference, Difference::BuiltTwice { .. })),
        "{found:?}"
    );

    // Keeps what it found when it was laid out in a kept tree, as a list
    // keeps its extents: 300 high until it has been shown, 240 after.
    struct Remembering(Rc<Cell<f32>>);
    impl Hash for Remembering {
        fn hash<H: Hasher>(&self, _: &mut H) {}
    }
    struct RememberingView(Rc<Cell<f32>>);
    impl Widget<(), Theme, Renderer> for RememberingView {
        fn size(&self) -> Size<Length> {
            Size::new(Length::Shrink, Length::Shrink)
        }
        fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &native::Limits) -> native::Node {
            if !crate::layout::is_speculative() {
                self.0.set(240.0);
            }
            native::Node::new(Size::new(100.0, self.0.get()))
        }
        fn draw(
            &self,
            _: &Tree,
            _: &mut Renderer,
            _: &Theme,
            _: &cosmic::iced::advanced::renderer::Style,
            _: cosmic::iced::advanced::Layout<'_>,
            _: cosmic::iced::advanced::mouse::Cursor,
            _: &cosmic::iced::Rectangle,
        ) {
        }
    }
    impl<'a> Leaf<'a, ()> for Remembering {
        fn view(&self, _: Level) -> Element<'a, ()> {
            Element::new(RememberingView(self.0.clone()))
        }
    }
    let found = check(&Remembering(Rc::new(Cell::new(300.0))), &renderer);
    assert!(
        found.contains(&Difference::AfterShown {
            form: Level::Preferred,
            room: Size::INFINITE,
            before: Size::new(100.0, 300.0),
            after: Size::new(100.0, 240.0),
        }),
        "{found:?}"
    );
    assert!(
        !found
            .iter()
            .any(|difference| matches!(difference, Difference::BuiltTwice { .. })),
        "{found:?}"
    );

    // Forms that do not start at Preferred.
    #[derive(Hash)]
    struct LateForms;
    impl<'a> Leaf<'a, ()> for LateForms {
        fn view(&self, _: Level) -> Element<'a, ()> {
            widget::Space::new().width(10).height(10).into()
        }
        fn forms(&self) -> &'static [Level] {
            &[Level::Mild, Level::Strong]
        }
    }
    assert_eq!(check(&LateForms, &renderer), [Difference::Forms]);
}

// The cost of keeping answers by value: times, printed and not asserted.
// Run in release mode with `--ignored --nocapture`.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_answers_kept_by_value() {
    let renderer = renderer();
    let median = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let rows = 60;
    let leaves = (rows * 2) as f64;
    let shown = Shown::rows(rows);
    println!(
        "| page | first pass, µs per leaf | unchanged pass, µs per leaf | builds first, unchanged |"
    );
    println!("|---|---|---|---|");
    for which in [
        Page::Flat,
        Page::Nested,
        Page::TwiceNested,
        Page::Scroller,
        Page::ScrollerOfLists,
    ] {
        let (mut first, mut unchanged, mut counts) = (Vec::new(), Vec::new(), (0, 0));
        for run in 0..24 {
            drop_kept();
            let started = std::time::Instant::now();
            let built_first = pass(which, &shown, 800.0, &renderer).0;
            let first_time = started.elapsed();
            let started = std::time::Instant::now();
            let built_unchanged = pass(which, &shown, 800.0, &renderer).0;
            let unchanged_time = started.elapsed();
            // Three warm-ups.
            if run >= 3 {
                first.push(first_time.as_secs_f64() * 1e6 / leaves);
                unchanged.push(unchanged_time.as_secs_f64() * 1e6 / leaves);
                counts = (built_first, built_unchanged);
            }
        }
        println!(
            "| {which:?} | {:.1} | {:.1} | {}, {} |",
            median(first),
            median(unchanged),
            counts.0,
            counts.1
        );
    }
    // What is added for a leaf that is a value: hashing it when its part is
    // made, and looking its answers up. Hashing alone, for a label and a
    // button of the pages above:
    let mut hashing = Vec::new();
    for _ in 0..21 {
        let labels: Vec<_> = (0..rows)
            .map(|row| Label::new(format!("Row {row:03}: show the reading column here")))
            .collect();
        let started = std::time::Instant::now();
        let mut sum = 0u128;
        for label in &labels {
            sum ^= value_of::<(), _>(label).hash;
        }
        hashing.push(started.elapsed().as_secs_f64() * 1e9 / rows as f64);
        std::hint::black_box(sum);
    }
    // And building the page's parts without laying anything out.
    let mut building = Vec::new();
    for _ in 0..21 {
        let built = Rc::new(Cell::new(0));
        let started = std::time::Instant::now();
        let widget = page(Page::Flat, &shown, &built);
        building.push(started.elapsed().as_secs_f64() * 1e6 / leaves);
        drop(widget);
    }
    println!();
    println!(
        "hashing one label's type and value: {:.0} ns",
        median(hashing)
    );
    println!(
        "building the flat page's parts (texts formatted, values hashed, parts made): {:.2} µs per leaf",
        median(building)
    );
}

// The unchanged pass as an app has it: one widget tree kept across passes.
// Each pass makes the view again (the values, their hashes, the parts),
// diffs it against the kept tree, and lays it out.
//
// That is what the pinned iced does for a window after a message (the
// fork at `cb889ef`). `iced/winit/src/lib.rs`, lines 1598 to 1613: when
// there is a message, every window's interface is turned into its cache
// (`ui.into_cache()`, which keeps the widget tree and nothing else:
// `Cache { state: self.state }`), `update` runs, and every window's
// interface is built again from `program.view(id)`. And
// `iced/runtime/src/user_interface.rs`, lines 103 to 117, in
// `UserInterface::build`: `state.diff(root.as_widget_mut())`, then
// `root.as_widget_mut().layout(&mut state, renderer, &Limits::new(
// Size::ZERO, bounds))`. So the tree is kept and the view and its layout
// are made again, for every window, on every message.
//
// Not measured here: drawing; the other windows, which are built again
// too; the named widget state that `build` takes out of the tree and puts
// back; and the second layout a redraw makes when a widget asks for one. The phases
// are timed apart; the experiment (`try-combined.md`, 5.2) timed the
// layout alone, with the same kept tree.
#[test]
#[ignore = "a measurement: run it in release mode with --nocapture"]
fn the_cost_of_an_unchanged_pass_with_a_kept_tree() {
    use std::time::{Duration, Instant};
    let renderer = renderer();
    let rows = 60;
    let leaves = (rows * 2) as f64;
    let shown = Shown::rows(rows);
    let limits = native::Limits::new(Size::ZERO, Size::new(800.0, 4000.0));
    let per_leaf = |mut times: Vec<Duration>| {
        times.sort();
        times[times.len() / 2].as_secs_f64() * 1e6 / leaves
    };
    println!("| page | view made | diff | layout | of which leaves drawn | whole pass | builds |");
    println!("|---|---|---|---|---|---|---|");
    for which in [
        Page::Flat,
        Page::Nested,
        Page::TwiceNested,
        Page::Scroller,
        Page::ScrollerOfLists,
    ] {
        drop_kept();
        let built = Rc::new(Cell::new(0));
        let mut widget = page(which, &shown, &built);
        let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
        widget.layout(&mut tree, &renderer, &limits);
        let (mut made, mut diffed, mut laid, mut drawn, mut whole) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut builds = 0;
        for run in 0..43 {
            built.set(0);
            DRAWING.with(|drawing| drawing.set(Duration::ZERO));
            let started = Instant::now();
            widget = page(which, &shown, &built);
            let view_made = started.elapsed();
            let started = Instant::now();
            tree.diff(&mut widget as &mut dyn Widget<(), Theme, Renderer>);
            let diff = started.elapsed();
            let started = Instant::now();
            widget.layout(&mut tree, &renderer, &limits);
            let layout = started.elapsed();
            if run >= 3 {
                made.push(view_made);
                diffed.push(diff);
                laid.push(layout);
                drawn.push(DRAWING.with(Cell::get));
                whole.push(view_made + diff + layout);
                builds = built.get();
            }
        }
        println!(
            "| {which:?} | {:.2} | {:.2} | {:.1} | {:.1} | {:.1} | {builds} |",
            per_leaf(made),
            per_leaf(diffed),
            per_leaf(laid),
            per_leaf(drawn),
            per_leaf(whole),
        );
    }
}

// The derive: every field, and nothing asked of the message type.
#[test]
fn a_component_generic_over_its_message_is_a_value() {
    // Not hashable, not comparable, not anything.
    #[derive(Clone)]
    struct Opaque(#[allow(dead_code)] f32);
    let hash = |label: &str, on_press: On<Opaque>| {
        value_of::<Opaque, _>(&Press {
            label: label.into(),
            on_press,
        })
        .hash
    };
    let send = || On::message(Opaque(1.0));
    assert_eq!(hash("Send", send()), hash("Send", On::message(Opaque(2.0))));
    assert_ne!(hash("Send", send()), hash("Sent", send()));
    assert_ne!(hash("Send", send()), hash("Send", On::nothing()));

    // A tuple struct, a field that is the parameter itself, and no field.
    #[derive(Value)]
    struct Pair<T>(T, LogicalPixels);
    #[derive(Value)]
    struct Nothing;
    let of = |value: &dyn Fn(&mut TwoHashers)| {
        let mut wide = TwoHashers(Default::default(), Default::default());
        value(&mut wide);
        wide.finish()
    };
    let pair =
        |text: &'static str, side: f32| of(&move |state| Pair(text, side.into()).hash(state));
    assert_eq!(pair("a", 1.0), pair("a", 1.0));
    assert_ne!(pair("a", 1.0), pair("b", 1.0));
    assert_ne!(pair("a", 1.0), pair("a", 2.0));
    assert_eq!(pair("a", 0.0), pair("a", -0.0));
    assert_eq!(
        of(&|state| Nothing.hash(state)),
        of(&|state| Nothing.hash(state))
    );
    assert_eq!(LogicalPixels::new(0.0), LogicalPixels::new(-0.0));
    assert_ne!(LogicalPixels::new(1.0), LogicalPixels::new(2.0));
}

// A length in text units is counted in the Interface style: a character
// is the width of its `0`, a line its line and an em its size, at each
// interface size, and a named measure is what it is.
#[test]
fn a_length_in_text_units_follows_the_interface_size() {
    use crate::text_style::tests::WithInterfaceSize;
    let renderer = renderer();
    let zero = || {
        layout::measure_element_in(
            || -> Element<'static, ()> { TextStyle::Interface.text("0").into() },
            &renderer,
            Size::INFINITE,
            true,
        )
    };
    let mut characters = Vec::new();
    // Each size, and the first again: what is kept of one size is not used
    // for another.
    for size in [
        InterfaceSize::Fourteen,
        InterfaceSize::Sixteen,
        InterfaceSize::Eighteen,
        InterfaceSize::Fourteen,
    ] {
        let _size = WithInterfaceSize::set(size);
        let pixels = f32::from(size.pixels());
        let zero = zero();
        assert!(zero.width > 0.0);
        assert_eq!(zero.height, TextStyle::Interface.line());
        assert_eq!(Extent::characters(10).pixels(), 10.0 * zero.width);
        assert_eq!(Extent::lines(3).pixels(), 3.0 * zero.height);
        assert_eq!(Extent::<Wide>::em(2.0).pixels(), 2.0 * pixels);
        assert_eq!(Extent::<High>::em(2.0).pixels(), 2.0 * pixels);
        assert_eq!(Extent::<Wide>::measure(measures::LABEL).pixels(), 160.0);
        characters.push(Extent::characters(10).pixels());
    }
    let [at_14, at_16, at_18, again] = characters[..] else {
        panic!("four sizes: {characters:?}");
    };
    assert!(at_14 < at_16 && at_16 < at_18, "{characters:?}");
    assert_eq!(again, at_14);
    assert_eq!(Extent::lines(1).pixels(), 20.0);
    // No floor is negative or not a number.
    assert_eq!(Extent::<Wide>::em(-1.0).pixels(), 0.0);
    assert_eq!(Extent::<Wide>::em(f32::NAN).pixels(), 0.0);
    assert_eq!(Extent::characters(0).pixels(), 0.0);
}

/// A row of `label` and a part 100 wide that is fixed, in a room `width`
/// wide: the row's height where it fits.
fn beside_a_fixed_part(label: Label<'static>, width: f32, renderer: &Renderer) -> Option<f32> {
    let fixed =
        crate::layout::child(|_| widget::Space::new().width(100).height(1).into()).weight(0.0);
    let mut widget: ResponsiveLevels<'static, ()> = stages(vec![Stage::new(
        Level::Preferred,
        row_child(vec![leaf(label).into(), fixed], GAP),
    )]);
    let mut tree = Tree::new(&widget as &dyn Widget<(), Theme, Renderer>);
    widget.layout(
        &mut tree,
        renderer,
        &native::Limits::new(Size::ZERO, Size::new(width, 4000.0)),
    );
    widget
        .selection()
        .and_then(|selection| selection.as_ref().ok())
        .map(|selected| selected.geometry.size.height)
}

// A label shrinks to the label floor and wraps; a floor is never more than
// what the part prefers; and a label of one line is fixed.
#[test]
fn a_label_shrinks_to_the_label_floor_and_wraps() {
    let renderer = renderer();
    drop_kept();
    let long = || Label::new("Show the reading column beside the conversation");
    let size = |label: Label<'static>| {
        layout::measure_element_in(
            || <Label as Leaf<()>>::view(&label, Level::Preferred),
            &renderer,
            Size::INFINITE,
            true,
        )
    };
    let one_line = size(long());
    assert!(one_line.width > 200.0, "{one_line:?}");
    // Room for all of it: one line.
    let roomy = one_line.width + GAP + 100.0;
    assert_eq!(
        beside_a_fixed_part(long(), roomy, &renderer),
        Some(one_line.height)
    );
    // At the floor, 160 + 8 + 100: it fits, wrapped.
    let at_floor = beside_a_fixed_part(long(), 268.0, &renderer);
    assert!(
        at_floor.is_some_and(|height| height > one_line.height),
        "{at_floor:?}"
    );
    // Below the floor it does not fit.
    assert_eq!(beside_a_fixed_part(long(), 267.0, &renderer), None);

    // A short label's floor is its own width, not 160.
    let short = size(Label::new("To"));
    assert!(short.width < 160.0);
    let exactly = short.width + GAP + 100.0;
    assert_eq!(
        beside_a_fixed_part(Label::new("To"), exactly, &renderer),
        Some(short.height)
    );
    assert_eq!(
        beside_a_fixed_part(Label::new("To"), exactly - 1.0, &renderer),
        None
    );

    // One line: fixed at its own width, so it fits only where all of it
    // does.
    assert_eq!(
        beside_a_fixed_part(long().one_line(), roomy, &renderer),
        Some(one_line.height)
    );
    assert_eq!(
        beside_a_fixed_part(long().one_line(), roomy - 1.0, &renderer),
        None
    );
    assert_eq!(
        <Label as Leaf<()>>::width(&long()),
        Width::shrinks_to(measures::LABEL).and_grows()
    );
    assert_eq!(<Label as Leaf<()>>::width(&long().one_line()), Width::Fixed);
}

// Where its holder gives a one-line label less than its width it stays one
// line (and is cut); a label that wraps takes more lines. Both are
// functions of their value.
#[test]
fn a_one_line_label_stays_one_line_in_less_room() {
    let renderer = renderer();
    let long = || Label::new("Show the reading column beside the conversation");
    let in_room = |label: Label<'static>, width: f32| {
        layout::measure_element_in(
            || <Label as Leaf<()>>::view(&label, Level::Preferred),
            &renderer,
            Size::new(width, f32::INFINITY),
            true,
        )
    };
    let whole = in_room(long().one_line(), f32::INFINITY);
    let cut = in_room(long().one_line(), 80.0);
    assert_eq!(cut.height, whole.height);
    assert!(cut.width <= 80.0, "{cut:?}");
    assert!(in_room(long(), 80.0).height > whole.height);
    assert_eq!(in_room(long(), f32::INFINITY), whole);
    for label in [
        long().one_line(),
        long()
            .one_line()
            .description("Beside the conversation, at the reading width."),
    ] {
        assert_eq!(check::<(), _>(&label, &renderer), [], "{label:?}");
    }
    // One line or not is part of the value.
    assert_ne!(
        value_of::<(), _>(&long()).hash,
        value_of::<(), _>(&long().one_line()).hash
    );
}

// Two types of one name written in two blocks of one function have one
// full name. The derive hashes where each is written, so they are kept
// under two keys though their data is equal.
#[test]
fn two_types_of_one_name_are_kept_apart() {
    fn key(narrow: bool) -> (&'static str, u128) {
        if narrow {
            #[derive(Value)]
            struct Dot;
            impl<'a> Leaf<'a, ()> for Dot {
                fn view(&self, _: Level) -> Element<'a, ()> {
                    widget::Space::new().width(10).height(10).into()
                }
            }
            (std::any::type_name::<Dot>(), value_of::<(), _>(&Dot).hash)
        } else {
            #[derive(Value)]
            struct Dot;
            impl<'a> Leaf<'a, ()> for Dot {
                fn view(&self, _: Level) -> Element<'a, ()> {
                    widget::Space::new().width(99).height(10).into()
                }
            }
            (std::any::type_name::<Dot>(), value_of::<(), _>(&Dot).hash)
        }
    }
    let (narrow, wide) = (key(true), key(false));
    assert_eq!(narrow.0, wide.0);
    assert_ne!(narrow.1, wide.1);
    assert_eq!(key(true).1, narrow.1);
}
