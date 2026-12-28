// SPDX-License-Identifier: GPL-3.0-only
//! The busy mark under a window owner, through the native runtime: a frame
//! clock delivers each frame at the moment the window asked for it, and
//! counts them.

use super::*;
use crate::test_renderer::renderer;
use crate::window::WindowUi;
use cosmic::iced::Point;
use cosmic::iced::advanced::renderer::Headless as _;
use cosmic::iced::advanced::widget::Id;
use cosmic::iced::runtime::{UserInterface, user_interface};
use std::cell::Cell;
use std::rc::Rc;

type Message = ();

/// A stand-in for libcosmic's animation: counts the frames it is handed,
/// and asks for the next frame on each, as libcosmic's does
struct Probe(Rc<Cell<usize>>);

// A stand-in for a widget of libcosmic's, which asks iced directly: its
// `update` is excepted from the rule of frames, which is for the kit's own
// widgets.
impl Widget<Message, Theme, Renderer> for Probe {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(16.0), Length::Fixed(16.0))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, 16.0, 16.0)
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of frames: a stand-in for a widget of libcosmic's, which asks iced's shell directly, as the widget it stands for does"
    )]
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.0.set(self.0.get() + 1);
            shell.request_redraw();
        }
    }
}

/// Something else in the window: a timed frame half a second on, claimed by
/// nobody (an animation of libcosmic's, say); output at the display's rate;
/// or a tooltip's opening delay, renewed half a second on as the pointer
/// moves
#[derive(Clone, Copy)]
enum Other {
    Unclaimed,
    Output,
    Delay,
}

// A stand-in for a widget of libcosmic's, which asks iced directly: its
// `update` is excepted from the rule of frames, which is for the kit's own
// widgets.
impl Widget<Message, Theme, Renderer> for Other {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(1.0), Length::Fixed(1.0))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, 1.0, 1.0)
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of frames: a stand-in for a widget of libcosmic's, which asks iced's shell directly, as the widget it stands for does"
    )]
    fn update(
        &mut self,
        _: &mut Tree,
        event: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        match (self, event) {
            (Other::Unclaimed, Event::Window(window::Event::RedrawRequested(now))) => {
                shell.request_redraw_at(*now + Duration::from_millis(500))
            }
            (Other::Output, Event::Window(window::Event::RedrawRequested(_))) => {
                shell.request_redraw()
            }
            (Other::Delay, Event::Mouse(mouse::Event::CursorMoved { .. })) => {
                shell.request_redraw_at(Instant::now() + Duration::from_millis(900))
            }
            _ => {}
        }
    }
}

/// A widget with a popup that takes every event it is handed (a menu
/// open), so that iced does not hand the window's root what it took
struct Grab;

impl Widget<Message, Theme, Renderer> for Grab {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(1.0), Length::Fixed(1.0))
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, 1.0, 1.0)
    }
    fn draw(
        &self,
        _: &Tree,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
    }
    fn overlay<'b>(
        &'b mut self,
        _: &'b mut Tree,
        _: Layout<'b>,
        _: &Renderer,
        _: &Rectangle,
        _: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        Some(overlay::Element::new(Box::new(Grabbing)))
    }
}

struct Grabbing;

impl overlay::Overlay<Message, Theme, Renderer> for Grabbing {
    fn layout(&mut self, _: &Renderer, _: Size) -> layout::Node {
        layout::Node::new(Size::new(10.0, 10.0))
    }
    fn draw(
        &self,
        _: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        _: Layout<'_>,
        _: mouse::Cursor,
    ) {
    }
    fn update(
        &mut self,
        _: &Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        shell.capture_event();
    }
}

/// What a test window holds
#[derive(Clone)]
struct Scene {
    /// Probed busy marks, each counting the frames it hands on
    probes: Vec<Rc<Cell<usize>>>,
    /// Real ones: libcosmic's spinner and bar
    spinners: usize,
    others: Vec<Other>,
    /// A one-line field, its caret blinking as libcosmic has it
    field: bool,
    /// A spinner 64 px across, first in the row, whose pose a test reads
    large: bool,
    /// A line-sized spinner beside Interface text, first in the row, whose
    /// stroke a test reads
    line: bool,
    /// A widget whose popup takes every event it is handed
    grab: bool,
}

impl Scene {
    fn probes(count: usize) -> Self {
        Self {
            probes: (0..count).map(|_| Rc::new(Cell::new(0))).collect(),
            spinners: 0,
            others: Vec::new(),
            field: false,
            large: false,
            line: false,
            grab: false,
        }
    }
    fn handed(&self) -> usize {
        self.probes
            .iter()
            .map(|probe| probe.get())
            .max()
            .unwrap_or(0)
    }
    fn view(&self) -> Element<'static, Message> {
        let mut row = cosmic::iced::widget::Row::new();
        if self.large {
            row = row.push(spinner(TextStyle::Interface).sized(64.0));
        }
        if self.line {
            row = row.push(spinner(TextStyle::Interface).line_sized());
        }
        for probe in &self.probes {
            row = row.push(Element::new(Stepped {
                content: Element::new(Probe(probe.clone())),
            }));
        }
        for _ in 0..self.spinners {
            row = row
                .push(spinner(TextStyle::Interface))
                .push(bar(None).width(Length::Fixed(80.0)));
        }
        for other in &self.others {
            row = row.push(Element::new(*other));
        }
        if self.field {
            thread_local! {
                static BOX: &'static crate::ShortTextBox = Box::leak(Box::new(crate::ShortTextBox::starting_with("text")));
            }
            let text_box = BOX.with(|text_box| *text_box);
            let mut field = crate::short_text_box::text(text_box, "", |_| ())
                .id(Id::new("field"))
                .width(Length::Fixed(200.0));
            // In the household text menu, as every app's field is: not
            // libcosmic's own context menu
            cosmic::widget::text_context_menu::TextMenuTarget::use_external_text_menu(&mut field);
            row = row.push(field);
        }
        if self.grab {
            row = row.push(Element::new(Grab));
        }
        row.into()
    }
}

struct Harness {
    /// Where the pointer is, as the last move put it
    pointer: Point,
    /// How many messages the window has published
    published: usize,
    owner: WindowUi<()>,
    scene: Scene,
    renderer: Renderer,
    cache: Option<user_interface::Cache>,
}

impl Harness {
    /// A window in front, as the app records it from the compositor
    fn new(scene: Scene) -> Self {
        let window = Self::opened(scene);
        window.owner.set_focused_for_tests(true);
        window
    }

    /// A window as it opens, before the app has heard of its focus
    fn opened(scene: Scene) -> Self {
        Self {
            pointer: Point::new(1.0, 1.0),
            published: 0,
            owner: WindowUi::new(crate::window::fixture::icon),
            scene,
            renderer: renderer(),
            cache: None,
        }
    }

    /// The window went behind another, or came to the front: the event iced
    /// hands the window, which its owner records
    fn focus(&mut self, focused: bool) -> window::RedrawRequest {
        self.send(Event::Window(if focused {
            window::Event::Focused
        } else {
            window::Event::Unfocused
        }))
    }

    /// Deliver `event`; what the window asks for after it
    fn send(&mut self, event: Event) -> window::RedrawRequest {
        self.send_all(&[event])
    }

    /// Deliver `events` in one batch, as iced does with what came at once
    fn send_all(&mut self, events: &[Event]) -> window::RedrawRequest {
        for event in events {
            if let Event::Mouse(mouse::Event::CursorMoved { position }) = event {
                self.pointer = *position;
            }
        }
        let view = self.scene.view();
        let root: Element<'_, crate::window::UiEvent<(), Message>> =
            self.owner.mount(view, Vec::new(), |message| message).into();
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, Size::new(400.0, 100.0), cache, &mut self.renderer);
        let mut messages = Vec::new();
        let (state, _) = ui.update(
            events,
            mouse::Cursor::Available(self.pointer),
            &mut self.renderer,
            &mut cosmic::iced::advanced::clipboard::Null,
            &mut messages,
        );
        self.cache = Some(ui.into_cache());
        self.published += messages.len();
        match state {
            user_interface::State::Updated { redraw_request, .. } => redraw_request,
            user_interface::State::Outdated => window::RedrawRequest::NextFrame,
        }
    }

    /// `operation` run over the window, as a task the app runs does
    /// between update passes (a field focused on opening, by Tab)
    fn operate(&mut self, operation: &mut dyn cosmic::iced::advanced::widget::Operation) {
        let view = self.scene.view();
        let root: Element<'_, crate::window::UiEvent<(), Message>> =
            self.owner.mount(view, Vec::new(), |message| message).into();
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, Size::new(400.0, 100.0), cache, &mut self.renderer);
        ui.operate(&self.renderer, operation);
        self.cache = Some(ui.into_cache());
    }

    /// The window as drawn now: RGBA, 400 by 100, on white
    fn draw(&mut self) -> Vec<u8> {
        let view = self.scene.view();
        let root: Element<'_, crate::window::UiEvent<(), Message>> =
            self.owner.mount(view, Vec::new(), |message| message).into();
        let cache = self.cache.take().unwrap_or_default();
        let mut ui = UserInterface::build(root, Size::new(400.0, 100.0), cache, &mut self.renderer);
        let theme = Theme::light();
        ui.draw(
            &mut self.renderer,
            &theme,
            &renderer::Style::default(),
            mouse::Cursor::Unavailable,
        );
        self.cache = Some(ui.into_cache());
        self.renderer
            .screenshot(Size::new(400, 100), 1.0, cosmic::iced::Color::WHITE)
    }

    fn frame(&mut self, at: Instant) -> window::RedrawRequest {
        self.send(Event::Window(window::Event::RedrawRequested(at)))
    }

    /// Frames from `from` for `span`, each at the moment the window asked
    /// for (a frame at once: 16 ms on); how many, and the request left at
    /// the end
    fn run(&mut self, from: Instant, span: Duration) -> (usize, window::RedrawRequest) {
        let until = from + span;
        let mut at = from;
        let mut frames = 0;
        loop {
            let asked = self.frame(at);
            frames += 1;
            let next = match asked {
                window::RedrawRequest::NextFrame => at + Duration::from_millis(16),
                window::RedrawRequest::At(next) => next.max(at + Duration::from_millis(1)),
                window::RedrawRequest::Wait => return (frames, asked),
            };
            if next >= until {
                return (frames, asked);
            }
            at = next;
        }
    }
}

fn moved() -> Event {
    Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(2.0, 2.0),
    })
}

const SECONDS: u64 = 2;
/// Frames in [`SECONDS`] at [`RATE`]: one more or less for where the grid
/// falls against the start
fn at_rate(frames: usize) -> bool {
    let expected = (RATE as u64 * SECONDS) as usize;
    (expected - 1..=expected + 1).contains(&frames)
}

#[test]
fn the_steps_are_on_one_grid() {
    let epoch = Instant::now();
    let at = |ms: u64| epoch + Duration::from_millis(ms);
    assert_eq!(STEP, Duration::from_millis(100));
    // The module's example
    assert_eq!(next_step(epoch, at(1234)), at(1300));
    assert_eq!(next_step(epoch, at(1260)), at(1300));
    // At a step, the next one
    assert_eq!(next_step(epoch, at(1300)), at(1400));
    // Before the grid starts, its first step
    assert_eq!(next_step(at(500), at(100)), at(600));
}

#[test]
fn a_window_in_front_steps_at_the_rate_idle_or_not() {
    let scene = Scene::probes(1);
    let mut window = Harness::new(scene.clone());
    window.send(moved());
    let start = Instant::now();
    let (frames, _) = window.run(start, Duration::from_secs(SECONDS));
    assert!(at_rate(frames), "{frames} frames in use");
    assert!(
        at_rate(scene.handed()),
        "{} steps handed on in use",
        scene.handed()
    );
    // Idle: more than five seconds without input, still at the rate
    let idle = start + Duration::from_secs(6);
    let handed = scene.handed();
    let (frames, _) = window.run(idle, Duration::from_secs(SECONDS));
    assert!(at_rate(frames), "{frames} frames idle");
    assert!(at_rate(scene.handed() - handed));
}

#[test]
fn behind_others_it_stands_still_and_moves_on_when_back() {
    let scene = Scene::probes(1);
    let mut window = Harness::new(scene.clone());
    let start = Instant::now();
    window.run(start, Duration::from_secs(1));
    let handed = scene.handed();
    window.focus(false);
    let later = start + Duration::from_secs(2);
    let (frames, left) = window.run(later, Duration::from_secs(SECONDS));
    // The frame in hand, and nothing asked after it
    assert_eq!((frames, left), (1, window::RedrawRequest::Wait));
    // One frame handed on, which sets it at its resting pose; then none
    assert_eq!(scene.handed(), handed + 1, "it moved while behind others");
    // Back in front: a frame at once, and the rate again
    assert_eq!(window.focus(true), window::RedrawRequest::NextFrame);
    let back = later + Duration::from_secs(SECONDS + 1);
    let (frames, _) = window.run(back, Duration::from_secs(SECONDS));
    assert!(at_rate(frames), "{frames} frames back in front");
}

#[test]
fn behind_others_it_stands_still_while_the_window_draws_for_output() {
    let mut scene = Scene::probes(1);
    scene.others.push(Other::Output);
    let mut window = Harness::new(scene.clone());
    let start = Instant::now();
    // In front, with output at the display's rate: the mark moves only at
    // its steps
    let (frames, _) = window.run(start, Duration::from_secs(SECONDS));
    assert!(frames > 100, "{frames}: the output's frames");
    assert!(
        at_rate(scene.handed()),
        "{} steps handed on",
        scene.handed()
    );
    // Behind others, the output still draws (as the app throttles it), and
    // the mark does not move
    window.focus(false);
    let handed = scene.handed();
    let (frames, _) = window.run(start + Duration::from_secs(3), Duration::from_secs(SECONDS));
    assert!(frames > 100);
    // The resting pose's one frame, then none, however often it draws
    assert_eq!(scene.handed(), handed + 1);
}

#[test]
fn a_hidden_window_draws_nothing() {
    let scene = Scene::probes(1);
    let mut window = Harness::new(scene.clone());
    window.owner.set_suspended_for_tests(true);
    let (frames, left) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert_eq!((frames, left), (1, window::RedrawRequest::Wait));
    // Only the frame that sets its resting pose
    assert_eq!(scene.handed(), 1);
}

#[test]
fn several_marks_share_each_frame() {
    let scene = Scene::probes(3);
    let mut window = Harness::new(scene.clone());
    let (frames, _) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert!(at_rate(frames), "{frames} frames for three marks");
    for probe in &scene.probes {
        assert!(at_rate(probe.get()));
    }
}

/// A timed frame nobody claimed (libcosmic's own animations) is drawn as
/// asked, idle or not: nothing the policy does not know stalls
#[test]
fn an_unclaimed_timed_frame_is_kept_in_an_idle_window() {
    let mut scene = Scene::probes(0);
    scene.others.push(Other::Unclaimed);
    let mut window = Harness::new(scene);
    let idle = Instant::now() + Duration::from_secs(6);
    let (frames, _) = window.run(idle, Duration::from_secs(SECONDS));
    assert!(
        frames >= 4,
        "{frames} frames for an animation asking every half second"
    );
}

/// A granted step stays asked for: a later pass that asks for a later
/// frame (a tooltip's delay renewed as the pointer moves) does not replace
/// it, as iced would
#[test]
fn a_later_timed_request_does_not_delay_the_marks_step() {
    let mut scene = Scene::probes(1);
    scene.others.push(Other::Delay);
    let mut window = Harness::new(scene);
    // The grid set before the start, as in a running app
    let _ = *EPOCH;
    let start = Instant::now();
    let step = match window.frame(start) {
        window::RedrawRequest::At(step) => step,
        other => panic!("the mark's step: {other:?}"),
    };
    assert!(step <= start + STEP);
    let moved = window.send(Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(3.0, 3.0),
    }));
    assert_eq!(
        moved,
        window::RedrawRequest::At(step),
        "the step, not the tooltip's later delay"
    );
    // Behind others, it is not asked for again
    window.focus(false);
    let moved = window.send(Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(4.0, 4.0),
    }));
    assert_ne!(moved, window::RedrawRequest::At(step));
}

/// A window opened behind others (no focus event yet) holds its busy mark
/// still; the app's record of its coming to the front starts it
#[test]
fn a_new_window_holds_its_mark_until_it_comes_to_the_front() {
    let scene = Scene::probes(1);
    let mut window = Harness::opened(scene.clone());
    assert!(!window.owner.presence().focused());
    let (frames, left) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert_eq!((frames, left), (1, window::RedrawRequest::Wait));
    // At its resting pose from the first frame: one frame handed on
    assert_eq!(scene.handed(), 1);
    assert_eq!(window.focus(true), window::RedrawRequest::NextFrame);
    let (frames, _) = window.run(
        Instant::now() + Duration::from_secs(3),
        Duration::from_secs(SECONDS),
    );
    assert!(at_rate(frames), "{frames} frames once in front");
}

#[test]
fn a_determinate_bar_is_libcosmics_own() {
    // Built as libcosmic's own bar, not stepped: its chase to a new value
    // goes at the display's rate and ends when it settles
    let element: Element<'static, Message> = bar(Some(0.5)).width(Length::Fixed(80.0)).into();
    assert_ne!(element.as_widget().tag(), tree::Tag::of::<Due>());
    let busy: Element<'static, Message> = bar(None).into();
    assert_eq!(busy.as_widget().tag(), tree::Tag::of::<Due>());
}

/// How much of the large spinner's ring its arc covers, as drawn: the share
/// of 72 directions round its centre in which the ring is the arc's strong
/// colour rather than the faint track
fn arc_share(pixels: &[u8]) -> f32 {
    let (cx, cy, r) = (32.0_f32, 32.0_f32, 29.3_f32);
    let colour = |angle: f32| {
        let x = (cx + r * angle.cos()) as usize;
        let y = (cy + r * angle.sin()) as usize;
        let at = (y * 400 + x) * 4;
        let [red, green, blue] = [pixels[at], pixels[at + 1], pixels[at + 2]];
        // How far from grey (track, background) it is
        i32::from(red.max(green).max(blue)) - i32::from(red.min(green).min(blue))
    };
    let around: Vec<i32> = (0..72)
        .map(|step| colour(step as f32 * std::f32::consts::TAU / 72.0))
        .collect();
    let strongest = around.iter().copied().max().unwrap_or(0);
    around
        .iter()
        .filter(|&&c| c * 2 > strongest && c > 30)
        .count() as f32
        / 72.0
}

/// Held behind others, the mark rests at one legible pose, wherever its
/// animation was: an arc of about half the ring, not the dot it shrinks to
/// at the turn of its arc (2.95 s in: the end of its first contraction)
#[test]
fn a_held_mark_rests_at_a_legible_pose() {
    let mut shares = Vec::new();
    for ran in [400, 1600, 2950] {
        let mut scene = Scene::probes(0);
        scene.large = true;
        let mut window = Harness::new(scene);
        let start = Instant::now();
        window.run(start, Duration::from_millis(ran));
        window.focus(false);
        window.frame(start + Duration::from_millis(ran + 50));
        let share = arc_share(&window.draw());
        shares.push(share);
        assert!(
            (0.35..=0.7).contains(&share),
            "held after {ran} ms: the arc covers {share:.2} of the ring"
        );
    }
    assert!(
        shares
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.06),
        "the same pose each time: {shares:?}"
    );
}

/// The app's focus event for a new window was dropped (iced's subscription
/// queue was full): the window's own Focused event, which iced hands its
/// root and never drops, puts it in front, and its busy mark moves
#[test]
fn a_dropped_app_focus_event_is_made_good_by_the_windows_own() {
    let scene = Scene::probes(1);
    let mut window = Harness::opened(scene.clone());
    assert!(!window.owner.presence().focused());
    window.send(Event::Window(window::Event::Focused));
    assert!(window.owner.presence().focused(), "the window's own event");
    let (frames, _) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert!(at_rate(frames), "{frames} frames once in front");
    window.send(Event::Window(window::Event::Unfocused));
    assert!(!window.owner.presence().focused());
}

/// A popup that takes every event (a menu open) cannot leave its window
/// marked in front: Focused then Unfocused in one batch, the root sees both
#[test]
fn a_popup_cannot_keep_a_window_in_front() {
    let mut scene = Scene::probes(1);
    scene.grab = true;
    let mut window = Harness::new(scene);
    window.send(moved());
    window.send_all(&[
        Event::Window(window::Event::Focused),
        Event::Window(window::Event::Unfocused),
    ]);
    assert!(
        !window.owner.presence().focused(),
        "left behind others, as the last event says"
    );
    let (frames, _) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert!(frames <= 2, "{frames} frames behind others");
}

/// The field clicked in an empty window: (the window, when it was clicked)
fn clicked_field(scene: Scene) -> (Harness, Instant) {
    let mut window = Harness::new(scene);
    window.send(Event::Mouse(mouse::Event::CursorMoved {
        position: Point::new(30.0, 8.0),
    }));
    let at = Instant::now();
    window.send(Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    )));
    window.send(Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    )));
    (window, at)
}

/// A menu of the window's own (a native popup) has the keyboard: the
/// window is still in front, and a running agent's busy mark keeps
/// stepping; closed with the keyboard, the popup lets it go
#[test]
fn a_busy_mark_keeps_stepping_while_its_windows_own_menu_has_the_keyboard() {
    let scene = Scene::probes(1);
    let mut window = Harness::new(scene);
    // The popup: a view of its own, reporting to the window's record
    let mut renderer = renderer();
    let presence = window.owner.presence();
    let mut cache = Some(user_interface::Cache::default());
    let popup =
        |renderer: &mut Renderer, cache: &mut Option<user_interface::Cache>, event: Event| {
            let view: Element<'static, Message> = crate::frames::popup_of(
                presence.clone(),
                cosmic::iced::widget::Space::new().width(10).height(10),
            );
            let mut ui = UserInterface::build(
                view,
                Size::new(50.0, 50.0),
                cache.take().unwrap_or_default(),
                renderer,
            );
            let _ = ui.update(
                &[event],
                mouse::Cursor::Unavailable,
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
            *cache = Some(ui.into_cache());
        };
    // The keyboard goes from the window to its menu
    window.send(Event::Window(window::Event::Unfocused));
    popup(
        &mut renderer,
        &mut cache,
        Event::Window(window::Event::Focused),
    );
    assert!(window.owner.presence().focused());
    let (frames, _) = window.run(Instant::now(), Duration::from_secs(SECONDS));
    assert!(
        at_rate(frames),
        "{frames} frames while its menu has the keyboard"
    );
    // The menu closes with the keyboard: its view gone, it lets it go
    cache = None;
    drop(cache);
    assert!(
        !window.owner.presence().focused(),
        "nothing of the window has the keyboard"
    );
}

/// Reads a test window's suspension from a stand-in event: a move to x 1
/// hides it, to x 0 shows it
fn moved_to_hide(event: &Event) -> Option<bool> {
    match event {
        Event::Window(window::Event::Moved(at)) => Some(at.x > 0.5),
        _ => None,
    }
}

/// A window behind others with a busy mark held is hidden, comes to the
/// front while still hidden, then is shown: the pass that shows it wakes
/// the mark, whatever else redraws
#[test]
fn a_held_mark_wakes_when_its_window_is_shown_in_front() {
    let scene = Scene::probes(1);
    let mut window = Harness::new(scene.clone());
    window.owner.read_suspension(moved_to_hide);
    window.focus(false);
    window.frame(Instant::now());
    window.send(Event::Window(window::Event::Moved(Point::new(1.0, 0.0))));
    assert!(
        window.owner.presence().suspended(),
        "hidden, by the window's own event"
    );
    window.focus(true);
    let shown = window.send(Event::Window(window::Event::Moved(Point::new(0.0, 0.0))));
    assert!(!window.owner.presence().suspended());
    assert_eq!(
        shown,
        window::RedrawRequest::NextFrame,
        "the mark woken as the window is shown"
    );
}

/// Which field of `window` has the keyboard, by its id
fn focused_field(window: &mut Harness) -> Option<Id> {
    let mut probe = crate::popup::FocusProbe::default();
    window.operate(&mut probe);
    probe.focused
}

/// A window behind others with a focused field, its running time ticking,
/// cannot take the keyboard's input from the field the person clicked into
/// in another window: whether the first window's leaving comes before the
/// click or after it. The first window's interface lives on between its
/// frames, as iced keeps it when no message came (a rebuild is where
/// libcosmic lets a field go whose focus is not the app's last)
#[test]
fn a_window_behind_does_not_take_the_keyboard_from_another() {
    for leaves_first in [true, false] {
        let mut one = Scene::probes(1);
        one.field = true;
        let owner: &'static WindowUi<()> =
            Box::leak(Box::new(WindowUi::new(crate::window::fixture::icon)));
        owner.set_focused_for_tests(true);
        let mut renderer_one = renderer();
        let root: Element<'static, crate::window::UiEvent<(), Message>> = owner
            .mount(one.view(), Vec::new(), |message| message)
            .into();
        let mut first = UserInterface::build(
            root,
            Size::new(400.0, 100.0),
            user_interface::Cache::default(),
            &mut renderer_one,
        );
        let send_first = |first: &mut UserInterface<'static, _, Theme, Renderer>,
                          renderer: &mut Renderer,
                          events: &[Event]| {
            let _ = first.update(
                events,
                mouse::Cursor::Available(Point::new(30.0, 8.0)),
                renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
        };
        send_first(
            &mut first,
            &mut renderer_one,
            &[
                Event::Mouse(mouse::Event::CursorMoved {
                    position: Point::new(30.0, 8.0),
                }),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ],
        );
        let mut two = Scene::probes(0);
        two.field = true;
        let mut second = Harness::opened(two);
        let into_second = |second: &mut Harness| {
            second.focus(true);
            second.send(Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(30.0, 8.0),
            }));
            second.send(Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )));
            second.send(Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )));
        };
        if leaves_first {
            send_first(
                &mut first,
                &mut renderer_one,
                &[Event::Window(window::Event::Unfocused)],
            );
            into_second(&mut second);
        } else {
            into_second(&mut second);
            send_first(
                &mut first,
                &mut renderer_one,
                &[Event::Window(window::Event::Unfocused)],
            );
        }
        assert_eq!(
            focused_field(&mut second),
            Some(Id::new("field")),
            "clicked into"
        );
        // The first window's ticks behind others, then the second's frames
        let later = Instant::now() + Duration::from_secs(6);
        for step in 0..10 {
            send_first(
                &mut first,
                &mut renderer_one,
                &[Event::Window(window::Event::RedrawRequested(
                    later + Duration::from_millis(step * 100),
                ))],
            );
            second.frame(Instant::now());
        }
        assert_eq!(
            focused_field(&mut second),
            Some(Id::new("field")),
            "the second window's field lost the keyboard (the first window left first: {leaves_first})"
        );
    }
}

/// Carets blink (Juliet, 29 Nov: "Let cursors blink"): an idle focused
/// field asks for its blink's frames, about two a second, in front or
/// behind others, and nothing focuses it again
#[test]
fn an_idle_focused_field_blinks_as_it_asks() {
    let mut scene = Scene::probes(0);
    scene.field = true;
    let (mut window, clicked) = clicked_field(scene);
    let idle = clicked + Duration::from_secs(6);
    let (frames, left) = window.run(idle, Duration::from_secs(SECONDS));
    assert!((4..=8).contains(&frames), "{frames} frames idle: its blink");
    assert!(matches!(left, window::RedrawRequest::At(_)));
    window.focus(false);
    let (frames, _) = window.run(idle + Duration::from_secs(4), Duration::from_secs(SECONDS));
    assert!(
        (4..=8).contains(&frames),
        "{frames} frames behind others: its blink"
    );
    assert_eq!(focused_field(&mut window), Some(Id::new("field")));
}

/// The busy mark's size is an icon's relation to the text it stands beside,
/// letter-sized unless it is said to be line-sized: 16 and 20 at an
/// interface size of 14, 18 and 22 at 16, 20 and 24 at 18, and smaller by 2
/// beside a caption. Its box is that size.
#[test]
fn the_spinner_is_letter_sized_or_line_sized_beside_its_text() {
    use cosmic::iced::advanced::widget::Tree;
    let renderer = renderer();
    let size_of = |spinner: Spinner| {
        let mut element: Element<'static, Message> = spinner.into();
        let mut tree = Tree::new(element.as_widget());
        element
            .as_widget_mut()
            .layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, Size::new(400.0, 400.0)),
            )
            .size()
    };
    for (size, letter, line) in [
        (crate::view::InterfaceSize::Fourteen, 16.0, 20.0),
        (crate::view::InterfaceSize::Sixteen, 18.0, 22.0),
        (crate::view::InterfaceSize::Eighteen, 20.0, 24.0),
    ] {
        let _size = crate::text_style::tests::WithInterfaceSize::set(size);
        let beside = TextStyle::Interface;
        assert_eq!(
            size_of(spinner(beside)),
            Size::new(letter, letter),
            "{size:?}"
        );
        assert_eq!(
            size_of(spinner(beside).line_sized()),
            Size::new(line, line),
            "{size:?}"
        );
        assert_eq!(
            size_of(spinner(TextStyle::Caption)),
            Size::new(letter - 2.0, letter - 2.0),
            "a caption's at {size:?}"
        );
    }
}

/// The stroke follows the size by one rule, an eighth of it and a half:
/// the design's 2.5 at 16 and 3 at 20, where the toolkit's own would be 2
/// at both; and a mark 20 across has a stroke of 3 whether it is
/// line-sized at 14 or letter-sized at 18. What is then looked at is the
/// ring as drawn, line-sized at an interface size of 18: 24 across, its
/// stroke 3.5, so its ink starts 8.5 from the centre (the toolkit's 2
/// would start at 10).
#[test]
fn the_spinners_stroke_is_one_rule_of_its_size() {
    assert_eq!(
        [16.0, 18.0, 20.0, 22.0, 24.0].map(|size| Mark { size }.stroke()),
        [2.5, 2.75, 3.0, 3.25, 3.5]
    );
    let _size =
        crate::text_style::tests::WithInterfaceSize::set(crate::view::InterfaceSize::Eighteen);
    let mut scene = Scene::probes(0);
    scene.line = true;
    let mut window = Harness::new(scene);
    let start = Instant::now();
    window.run(start, Duration::from_millis(820));
    let pixels = window.draw();
    // The ink of the mark's box: what is far from the white ground
    let mut nearest = f32::INFINITY;
    let mut inked = 0;
    for y in 0..24 {
        for x in 0..24 {
            let i = (y * 400 + x) * 4;
            let dark = pixels[i..i + 3]
                .iter()
                .map(|&c| 255 - u32::from(c))
                .sum::<u32>();
            if dark > 150 {
                inked += 1;
                let (dx, dy) = (x as f32 + 0.5 - 12.0, y as f32 + 0.5 - 12.0);
                nearest = nearest.min((dx * dx + dy * dy).sqrt());
            }
        }
    }
    assert!(inked > 20, "the mark is drawn: {inked} pixels of ink");
    assert!(
        (8.0..9.3).contains(&nearest),
        "the ring's ink starts {nearest} from the centre"
    );
}
