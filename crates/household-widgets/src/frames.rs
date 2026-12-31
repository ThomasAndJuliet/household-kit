// SPDX-License-Identifier: GPL-3.0-only

//! Which frames a window draws: the household frame policy, one per window.
//!
//! A window's widgets ask iced for frames through their [`Shell`]: at once
//! (`NextFrame`), at a moment (`At`), or not at all (`Wait`). iced keeps
//! only the earliest request of an update pass, and a later pass's timed
//! request replaces a pending one (iced_winit's `Window::request_redraw`);
//! it redraws the whole window for it. Left alone, an animation in a window
//! behind others draws at the display's rate where nobody sees it. The
//! window owner ([`WindowUi::mount`](crate::window::WindowUi::mount), and
//! the wrapper it puts round the window's popups) applies this module's
//! policy to every update pass of its window, so every app that mounts its
//! windows through the owner gets the same rules.
//!
//! # What a window is doing
//!
//! Two facts about a window, each kept once, in its owner's [`Presence`],
//! and written by the owner alone, from the events iced hands the window
//! itself (which are never dropped):
//!
//! - **In front**: the window, or one of its own popups, has the keyboard.
//!   From the window's `Focused` and `Unfocused` events, and its popups'
//!   (a native popup's view is wrapped in [`popup_of`], which reports to
//!   its parent's record). The owner's popup wrapper lets these events
//!   through uncaptured, so the window's root sees every one, in order. A
//!   new window is behind others until told: a compositor that gives a new
//!   window the keyboard says so as it maps; one opened in the background
//!   gets nothing.
//! - **Suspended**: hidden or minimised, as the compositor says in the
//!   window's own state events. Their form is the platform's (Wayland's
//!   `WindowState`), so the app hands the owner a reader for them
//!   ([`WindowUi::read_suspension`](crate::window::WindowUi::read_suspension)).
//!
//! The app reads both back from the record ([`WindowUi::presence`]
//! (crate::window::WindowUi::presence): a terminal that takes output at a
//! lower rate behind others) and writes neither. Its own copies of these
//! events come through an iced subscription, after the window has handled
//! them, and are dropped when its queue is full: a record they wrote could
//! end wrong either way (a window being typed in recorded behind, with its
//! busy mark resting; a window behind stepping at ten a second). iced
//! offers no query of a window's focus to reconcile with either: winit's
//! `has_focus` is not implemented on Wayland.
//!
//! # Kinds of frame
//!
//! Household widgets declare their frames; they do not demand them
//! (29 Nov). A widget asks for a frame only through this module, saying what
//! it is for: [`request`] for a frame at a moment, [`redraw`] for one at
//! once, each with a [`Kind`]. No other part of household-widgets calls
//! the `Shell`'s redraw methods (a clippy `disallowed-methods` rule in the
//! crate's `clippy.toml` fails the build if one does); the few places that
//! carry or set aside other widgets' requests use [`ignoring_requests`] and
//! `forward_request` here. Widgets from elsewhere (libcosmic's and iced's:
//! their text fields' carets blinking, their animations) still ask iced
//! directly: what they ask is drawn as asked. Each rule is decided in one
//! place (`decide`):
//!
//! | asked for | hidden | behind others | in front |
//! |---|---|---|---|
//! | [`Kind::Motion`] (a busy mark, a switch's slide) | none | held: a mark stands still, a slide ends | kept |
//! | [`Kind::Timer`] (a running time's next second, an opening delay) | none | kept | kept |
//! | [`Kind::Change`] (what is shown changed: draw it once) | none | kept | kept |
//! | another widget's (`NextFrame`, an unclaimed `At`) | none | kept | kept |
//!
//! Carets blink as their fields have them, idle or behind others (29 Nov): the
//! policy has no part in them, and so never focuses a field, which could take
//! the keyboard's input from another window (libcosmic keeps one focused input
//! for the whole app).
//!
//! A claim is decided when it is made, so a busy mark knows at once whether
//! to move. A granted Motion or Timer frame stays the window's until it is
//! drawn: the owner asks for it again at the end of every update pass, so
//! that a later pass's timed request (a tooltip's opening delay, renewed as
//! the pointer moves) cannot replace it in iced.
//!
//! # Held motion
//!
//! A busy mark refused while its window is behind others or hidden stands
//! still. The owner remembers that it held one; at the end of the first
//! update pass in which the window is in front and shown again, whatever
//! event brought it there (its coming to the front, or its being shown), it
//! asks for a frame, which starts the mark moving again.
//!
//! A slide (a switch's knob going to its other end) is Motion too, and is
//! over in a fifth of a second. Refused, it does not wait: it is put at its
//! end, in the frame that was being drawn, and has nothing left to show when
//! the window is back. The owner remembers a refusal, not what it was for,
//! so the frame it asks for then is drawn for nothing: one frame, which
//! shows what was shown.
//!
//! # Example (checked by `frames_tests::the_module_example_holds`)
//!
//! A window in front; a busy mark claims a frame every 100 ms.
//!
//! - In use or idle: the busy mark's frames are kept; a field's caret, if
//!   one is focused, blinks as it asks.
//! - The window goes behind another: the busy mark is held and stands
//!   still; a running time's next second is kept.
//! - The window is minimised: nothing at all.
//!
//! Outside any window owner (a native popup no owner mounts) there is no
//! policy: [`request`] grants every frame as asked.

// This is the one module that asks the shell for frames (the crate's
// `clippy.toml`). The rule that refuses that everywhere else is a lint
// that holds other rules too (a text is made from a style, a measure has a
// name, a space is a step of the one scale), so it is not allowed on the
// whole module, which would let those past unseen here: each function
// below that asks the shell is excepted by itself, with the reason.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use crate::forward::InChild;
use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::renderer;
use cosmic::iced::advanced::widget::{Operation, Tree, Widget, tree};
use cosmic::iced::advanced::{Clipboard, Shell, mouse, overlay};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, window};
use cosmic::{Element, Renderer, Theme};

/// What a frame a widget claims is for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Movement for the eye: the busy mark, which says something is
    /// happening, and a slide, which shows where something went (a switch's
    /// knob). Kept while the window is in front. Refused while it is behind
    /// others or hidden, and what the widget then does is its own: a busy
    /// mark stands still until the window is back; a slide is put at its end
    Motion,
    /// What is shown changes at a known moment: a running time's next
    /// second, a tooltip's or a submenu's opening delay. Kept unless the
    /// window is hidden
    Timer,
    /// What is shown has changed (a hover, a focus moved, a list
    /// scrolled): drawn once, at once. Kept unless the window is hidden
    Change,
}

/// What is asked, as the policy sees it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Claimed(Kind),
    /// Anything nobody claimed: a frame at once, or at a moment
    Unclaimed,
}

/// What the policy decides of a frame
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grant {
    /// As asked
    Keep,
    /// None
    Drop,
    /// None, and the window comes back for it when it is in front again
    Hold,
}

/// A window's two facts, in front and suspended, as its owner records them
/// from the window's own events: one record, which the app reads (from any
/// thread) and does not write
#[derive(Clone, Debug, Default)]
pub struct Presence(Arc<PresenceState>);

#[derive(Debug, Default)]
struct PresenceState {
    /// The window itself has the keyboard
    window: AtomicBool,
    /// How many of its own popups have it
    popups: AtomicU32,
    suspended: AtomicBool,
}

impl Presence {
    /// Whether the window is in front: it, or one of its own popups, has
    /// the keyboard. A new one is not until it is told
    pub fn focused(&self) -> bool {
        self.0.window.load(Ordering::Relaxed) || self.0.popups.load(Ordering::Relaxed) > 0
    }

    /// Whether the window itself (and not merely one of its own popups) has
    /// the keyboard. A new window starts without it until the compositor says
    /// `Focused`, matching [`Self::focused`]: a window opened in the background
    /// gets no `Unfocused` event.
    pub(crate) fn window_has_keyboard(&self) -> bool {
        self.0.window.load(Ordering::Relaxed)
    }

    /// Whether the window is hidden or minimised
    pub fn suspended(&self) -> bool {
        self.0.suspended.load(Ordering::Relaxed)
    }

    /// The window itself took the keyboard, or lost it. Taking it back, it
    /// has it from all its popups
    pub(crate) fn set_window_focused(&self, focused: bool) {
        self.0.window.store(focused, Ordering::Relaxed);
        if focused {
            self.0.popups.store(0, Ordering::Relaxed);
        }
    }

    pub(crate) fn set_suspended(&self, suspended: bool) {
        self.0.suspended.store(suspended, Ordering::Relaxed);
    }

    fn popup_took_keyboard(&self) {
        self.0.popups.fetch_add(1, Ordering::Relaxed);
    }

    fn popup_left_keyboard(&self) {
        // Written on the UI thread only: a load and a store are enough
        let popups = self.0.popups.load(Ordering::Relaxed);
        self.0
            .popups
            .store(popups.saturating_sub(1), Ordering::Relaxed);
    }
}

/// What a window is doing, at one moment
#[derive(Clone, Copy, Debug)]
pub(crate) struct Window {
    pub(crate) focused: bool,
    pub(crate) suspended: bool,
}

/// The policy: what becomes of `ask` in `window`. The whole of the
/// module's table is here.
pub(crate) fn decide(window: &Window, ask: Ask) -> Grant {
    if window.suspended {
        return Grant::Drop;
    }
    match ask {
        Ask::Unclaimed | Ask::Claimed(Kind::Timer | Kind::Change) => Grant::Keep,
        Ask::Claimed(Kind::Motion) if window.focused => Grant::Keep,
        Ask::Claimed(Kind::Motion) => Grant::Hold,
    }
}

/// Reads a window's suspension from one of its own events, in its
/// platform's form (Wayland's `WindowState`): `None` for any other event
pub type SuspensionReader = fn(&Event) -> Option<bool>;

/// A window's frame state, kept by its owner across views
#[derive(Debug, Default)]
pub(crate) struct Frames {
    presence: Presence,
    /// The earliest granted Motion and Timer frames not drawn yet, asked
    /// for again at the end of every update pass
    pending: Cell<Pending>,
    /// A busy mark was held while the window was behind others or hidden
    held: Cell<bool>,
    /// The app's reader of the window's suspension, if it has one
    suspension: Cell<Option<SuspensionReader>>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    motion: Option<Instant>,
    timer: Option<Instant>,
}

/// What an update pass's [`Frames::begin`] hands to its [`Frames::end`]
#[must_use]
pub(crate) struct Begun {
    before: window::RedrawRequest,
}

fn earliest(a: Option<Instant>, b: Instant) -> Option<Instant> {
    Some(a.map_or(b, |a| a.min(b)))
}

impl Frames {
    pub(crate) fn presence(&self) -> &Presence {
        &self.presence
    }

    pub(crate) fn read_suspension(&self, reader: SuspensionReader) {
        self.suspension.set(Some(reader));
    }

    /// iced handing the window's root `event`: its focus and suspension
    /// events are what the window itself was told, never dropped, and the
    /// record's only source (the module's "What a window is doing")
    pub(crate) fn observe(&self, event: &Event) {
        match event {
            Event::Window(window::Event::Focused) => self.presence.set_window_focused(true),
            Event::Window(window::Event::Unfocused) => self.presence.set_window_focused(false),
            _ => {}
        }
        if let Some(suspended) = self.suspension.get().and_then(|read| read(event)) {
            self.presence.set_suspended(suspended);
        }
    }

    pub(crate) fn window(&self) -> Window {
        Window {
            focused: self.presence.focused(),
            suspended: self.presence.suspended(),
        }
    }

    /// Before the window's widgets see `event`
    pub(crate) fn begin<M>(&self, event: &Event, shell: &Shell<'_, M>) -> Begun {
        // A frame drawn: the claims it served are done; its widgets claim
        // their next ones as they see it
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let mut pending = self.pending.get();
            pending.motion = pending.motion.filter(|at| at > now);
            pending.timer = pending.timer.filter(|at| at > now);
            self.pending.set(pending);
        }
        Begun {
            before: shell.redraw_request(),
        }
    }

    /// A widget claims a frame of `kind` at `at`, during an update pass:
    /// what is granted
    fn claim(&self, kind: Kind, at: Instant) -> Grant {
        let grant = decide(&self.window(), Ask::Claimed(kind));
        if grant == Grant::Keep {
            let mut pending = self.pending.get();
            match kind {
                Kind::Motion => pending.motion = earliest(pending.motion, at),
                Kind::Timer => pending.timer = earliest(pending.timer, at),
                Kind::Change => {}
            }
            self.pending.set(pending);
        }
        // A busy mark refused, behind others or hidden: woken when the
        // window is in front and shown again
        if kind == Kind::Motion && grant != Grant::Keep {
            self.held.set(true);
        }
        grant
    }

    /// After the window's widgets saw the event: nothing while the window
    /// is hidden; the granted claims not drawn yet asked for again; a held
    /// busy mark woken once the window is in front and shown
    #[expect(
        clippy::disallowed_methods,
        reason = "the rule of frames: the window's owner applies the policy here, at the end of an update pass, and asks the shell for what it grants"
    )]
    pub(crate) fn end<M>(&self, begun: Begun, shell: &mut Shell<'_, M>) {
        let window = self.window();
        // What the widgets asked for and did not claim: as asked, unless
        // the window is hidden (the table's last row)
        if shell.redraw_request() != begun.before && decide(&window, Ask::Unclaimed) == Grant::Drop
        {
            Shell::replace_redraw_request(shell, begun.before);
        }
        if window.suspended {
            return;
        }
        let pending = self.pending.get();
        if let Some(at) = pending.motion
            && window.focused
        {
            shell.request_redraw_at(window::RedrawRequest::At(at));
        }
        if let Some(at) = pending.timer {
            shell.request_redraw_at(window::RedrawRequest::At(at));
        }
        if window.focused && self.held.replace(false) {
            shell.request_redraw();
        }
    }
}

/// Ask for a frame of `kind` at `at`, from a widget's `update`: asked for
/// and true when the window's policy grants it; false when the widget
/// should not have it (a busy mark stands still: its window is behind
/// others or hidden). Outside any window owner every frame is granted.
#[expect(
    clippy::disallowed_methods,
    reason = "the rule of frames: this is the door for a frame at a moment, and asks the shell once the policy has granted it"
)]
pub fn request<M>(shell: &mut Shell<'_, M>, kind: Kind, at: Instant) -> bool {
    let grant =
        crate::window::current_frames().map_or(Grant::Keep, |frames| frames.claim(kind, at));
    if grant == Grant::Keep {
        shell.request_redraw_at(window::RedrawRequest::At(at));
    }
    grant == Grant::Keep
}

/// Ask for a frame of `kind` at once, from a widget's `update` (what is
/// shown changed): asked for and true when the window's policy grants it
#[expect(
    clippy::disallowed_methods,
    reason = "the rule of frames: this is the door for a frame at once, and asks the shell once the policy has granted it"
)]
pub fn redraw<M>(shell: &mut Shell<'_, M>, kind: Kind) -> bool {
    let now = Instant::now();
    let grant =
        crate::window::current_frames().map_or(Grant::Keep, |frames| frames.claim(kind, now));
    if grant == Grant::Keep {
        shell.request_redraw();
    }
    grant == Grant::Keep
}

/// `update`, a widget of elsewhere's (libcosmic's spinner), run with any
/// frame it asks for set aside: the household widget round it asks for its
/// own frames instead
#[expect(
    clippy::disallowed_methods,
    reason = "the rule of frames: this is the door for setting aside what a widget of elsewhere's asked for, and puts back the request there was before"
)]
pub fn ignoring_requests<M, R>(
    shell: &mut Shell<'_, M>,
    update: impl FnOnce(&mut Shell<'_, M>) -> R,
) -> R {
    let before = shell.redraw_request();
    let done = update(shell);
    Shell::replace_redraw_request(shell, before);
    done
}

/// What a nested shell's widgets asked for, carried to its parent: no
/// frame of the carrier's own
#[expect(
    clippy::disallowed_methods,
    reason = "the rule of frames: a nested shell's request is carried to its parent as it was asked, and is no frame of the carrier's own"
)]
pub(crate) fn forward_request<A, B>(from: &Shell<'_, A>, to: &mut Shell<'_, B>) {
    to.request_redraw_at(from.redraw_request());
}

/// A native popup's view (a dropdown's list, a context menu: a surface of
/// its own), reporting to its parent window's record when it takes or
/// leaves the keyboard: the parent is in front while its own popup has the
/// keyboard. A popup closed while it has the keyboard lets it go
pub fn popup_of<'a, M: 'a>(parent: Presence, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    Element::new(PopupOf {
        parent,
        content: content.into(),
    })
}

struct PopupOf<'a, M> {
    parent: Presence,
    content: Element<'a, M>,
}

/// Whether a popup has counted itself into its parent's record; let go
/// when the popup's view is gone
struct Counted {
    parent: Presence,
    counted: bool,
}

impl Drop for Counted {
    fn drop(&mut self) {
        if self.counted {
            self.parent.popup_left_keyboard();
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for PopupOf<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Counted>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Counted {
            parent: self.parent.clone(),
            counted: false,
        })
    }

    forward_widget!(M, Theme, Renderer; children, diff, size, layout, operate, draw, mouse_interaction, overlay, drag_destinations);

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
        let counted = tree.state.downcast_mut::<Counted>();
        match event {
            Event::Window(window::Event::Focused) if !counted.counted => {
                counted.parent.popup_took_keyboard();
                counted.counted = true;
            }
            Event::Window(window::Event::Unfocused) if counted.counted => {
                counted.parent.popup_left_keyboard();
                counted.counted = false;
            }
            _ => {}
        }
        self.content.as_widget_mut().update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
}

#[cfg(test)]
#[path = "frames_tests.rs"]
mod frames_tests;
