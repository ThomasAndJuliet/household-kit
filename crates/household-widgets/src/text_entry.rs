// SPDX-License-Identifier: GPL-3.0-only

//! The box a person types a line into: the kit's own, on Iced's `text_input`.
//! `view::TextEntry` is what a view says, and `view::SearchBox` is the same box.
//!
//! **Who does what.** Iced's field places the caret, selects with the pointer and
//! the arrows, scrolls a long line sideways, blinks, and talks to the input method.
//! *The box makes every edit itself*: a letter, a word deleted, a paste, what an
//! input method gives. It says what it changed, and where the caret
//! was ([`Edit`]), and the application's box does that to what it holds
//! ([`ShortTextBox`](crate::ShortTextBox)). The field is then given what there is to
//! show, and never says anything itself.
//!
//! **A secret that is hidden is not in the toolkit.** The field is handed as many
//! dots as the secret has characters. What the box holds until the application
//! answers is wiped as it goes. A secret that is shown is drawn, and what draws a
//! text keeps it.
//!
//! **What there is between an edit and the application's answer** is what the box
//! believes ([`Belief`]): letters that come faster than views are built all count. It is
//! in the tree, as the window can be laid out in between, which makes the widget anew.
//! The next view of the application's has what became of them, and the caret goes where
//! that says: back, where an edit was not done.
//!
//! **The focus** can come and go by a press, a key or the application. It is noted in one
//! place, as an event comes and as it has been heard ([`TextEntry::note_focus`]), which
//! tells the application and lets go of what only a box with the focus has.
//!
//! **Keys**, while the box has the focus:
//!
//! - Undo and Redo by [`history_key`]; a secret has none and takes them all the same.
//! - Enter submits, with Shift too, once for each time it goes down. A key that was down
//!   as the focus came is held back by the window (`window_layers`, "Keys").
//! - Escape empties a search. Elsewhere, and where nothing is typed, it lets the focus
//!   go, and is the application's too.
//! - Tab, Up, Down, and what is held with Alt, Super or Ctrl and is no key of a text,
//!   are not the box's.
//!
//! **Disabled**, it is no stop, unless it has the focus: it keeps that, the caret and
//! the selection, so that a person goes on where they were. What they type then is
//! taken, or it would be the application's shortcuts, and does nothing.
//!
//! **A selection stays** when the focus goes, dimmed ([`kept`]): it is what a menu's
//! Copy means. The box draws the words itself whenever there is a selection, as Iced's
//! field has no colour for selected words and shows no selection without the focus.

use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;

use cosmic::iced::advanced::text::{self, Affinity, Paragraph as _, Renderer as _};
use cosmic::iced::advanced::widget::operation;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{
    Clipboard, InputMethod, Layout, Renderer as _, Shell, Widget, clipboard, input_method, layout,
    mouse, overlay, renderer,
};
use cosmic::iced::keyboard;
use cosmic::iced::widget::text_input::{self, TextInput, Value, cursor};
use cosmic::iced::{
    Alignment, Background, Border, Color, Event, Length, Point, Rectangle, Size, Vector, touch,
    window,
};
use cosmic::widget::text_context_menu::{TextAction, TextKind, TextMenuContext, TextMenuTarget};
use cosmic::{Element, Renderer, Theme};
use household_tones::Meaning;
use zeroize::Zeroizing;

use crate::characters::{Characters, count_of};
use crate::focus;
use crate::frames::{self, Kind};
use crate::kept;
use crate::look::{self, Look};
use crate::press::IsControl;
use crate::short_text_box::{Action, By, Edit, Place, Since, Span, joined};
use crate::spacing::{SPACE_XS, control_height, control_line_inset};
use crate::text_menu::TextMenuHistory;
use crate::text_style::TextStyle;
use crate::view::Measure;
use crate::window as kit_window;

#[path = "text_entry_keys.rs"]
mod keys;
use keys::Asked;

type Paragraph = <Renderer as text::Renderer>::Paragraph;
type FieldState = text_input::State<Paragraph>;

/// How much of what is typed may be seen, and where
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Secrecy {
    /// All of it, by all
    Open,
    /// It is shown, and not written out (`ShortTextBox::sensitive`)
    Sensitive,
    /// It is a secret: it has no history, and is dots unless it is `shown`
    Secret { shown: bool },
}

impl Secrecy {
    fn is_secret(self) -> bool {
        matches!(self, Self::Secret { .. })
    }

    fn is_hidden(self) -> bool {
        self == Self::Secret { shown: false }
    }
}

/// The colours that Iced's field draws with: the box draws all but the words, where
/// nothing of them is selected, and the caret
struct Paints {
    words: Color,
    placeholder: Color,
}

impl text_input::Catalog for Paints {
    type Class<'a> = ();

    fn default<'a>() -> Self::Class<'a> {}

    fn style(&self, (): &Self::Class<'_>, _: text_input::Status) -> text_input::Style {
        text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: self.placeholder,
            value: self.words,
            selection: Color::TRANSPARENT,
        }
    }
}

/// Iced's field. Its message says only that there is one: a field without is disabled
/// and shows no caret
type Field = TextInput<'static, (), Paints, Renderer>;

/// The box (the module's documentation).
pub(crate) struct TextEntry<'a, M> {
    pub(crate) id: Id,
    /// What the application holds
    value: &'a str,
    /// What the box made of it since the view was built
    edited: Option<Rc<Zeroizing<String>>>,
    /// As many dots as the value has characters, which is what the toolkit counts a
    /// caret's place in
    dots: Value,
    secrecy: Secrecy,
    /// Where the application's box stands
    place: Place,
    /// Which view of the application's this is from: it can be made several times, once for
    /// each time that the window is laid out
    view: u64,
    placeholder: Cow<'a, str>,
    on_action: Rc<dyn Fn(Action) -> M + 'a>,
    is_enabled: bool,
    /// Whether there is something to undo and to redo; nothing where no steps are kept
    pub(crate) steps: Option<(bool, bool)>,
    pub(crate) called: Option<Rc<str>>,
    /// What stands under the box or is the reason that it is disabled, for assistive
    /// technology alone
    pub(crate) description: Option<String>,
    pub(crate) meaning: Option<Meaning>,
    pub(crate) accepts: Option<fn(char) -> bool>,
    pub(crate) on_submit: Option<M>,
    /// Escape empties it, while something is typed
    pub(crate) is_emptied: bool,
    pub(crate) on_focus: Option<M>,
    pub(crate) on_unfocus: Option<M>,
    has_icon: bool,
    has_button: bool,
    /// The icon before the words and the button after them, or nothing
    ends: [Element<'a, M>; 2],
    /// How wide it is where nothing says how wide it may be
    own_width: Measure,
    field: Field,
}

/// What the box remembers from one view to the next, beside the field's own state
#[derive(Default)]
struct State {
    /// The words as they are shown, for a selection and for what stands without a caret
    words: text::paragraph::Plain<Paragraph>,
    /// The room of the field, in which it is laid out again after an edit
    room: Size,
    /// How far the words are moved to the left
    scrolled: f32,
    belief: Belief,
    /// The caret was put somewhere: the focus finds it there again. Until then it goes
    /// to the end
    is_placed: bool,
    /// Something was selected as the focus left, and is still
    keeps: bool,
    /// What the window said last, for a box that is in no window of the kit's
    window_is_behind: bool,
    /// The word that an input method has not given yet
    composing: Zeroizing<String>,
    /// It had the focus as that was last noted
    had_focus: bool,
    /// It has the focus, and the application is not told yet
    is_to_tell: bool,
    menu_at: Option<Point>,
    clipboard_has_text: bool,
    hovered: bool,
    shift_is_held: bool,
}

/// What the box takes for what is typed, from one view to the next
#[derive(Default)]
struct Belief {
    /// The view that it began with
    view: u64,
    /// The edits made since
    since: Since,
    /// What they made of it
    edited: Option<Rc<Zeroizing<String>>>,
}

impl Belief {
    fn of(view: u64, place: Place) -> Self {
        Self {
            view,
            since: Since {
                made: place.made,
                before: Vec::new(),
            },
            edited: None,
        }
    }

    /// A new view has the application's box at `place`: where the caret is to go, if that is
    /// elsewhere than the box has it
    fn answered(&self, place: Place) -> Option<Span> {
        if place.made == self.since.done() {
            return None;
        }
        // A new box says nothing of the caret
        (self.since.refused_at(place)).or_else(|| (!place.is_new).then_some(place.span))
    }
}

impl<'a, M> TextEntry<'a, M> {
    pub(crate) fn new(
        value: &'a str,
        secrecy: Secrecy,
        (place, view): (Place, u64),
        placeholder: Cow<'a, str>,
        on_action: Rc<dyn Fn(Action) -> M + 'a>,
        is_enabled: bool,
        own_width: Measure,
    ) -> Self
    where
        M: 'a,
    {
        let dots = dots(count_of(value));
        Self {
            // The toolkit keeps an unnamed widget's identity while it stands
            id: Id::unique(),
            field: field(value, &dots, secrecy, &placeholder, is_enabled),
            value,
            edited: None,
            dots,
            secrecy,
            place,
            view,
            placeholder,
            on_action,
            is_enabled,
            steps: None,
            called: None,
            description: None,
            meaning: None,
            accepts: None,
            on_submit: None,
            is_emptied: false,
            on_focus: None,
            on_unfocus: None,
            has_icon: false,
            has_button: false,
            ends: [nothing(), nothing()],
            own_width,
        }
    }

    /// With `icon` before the words, and `button` after them: a control in the box, which
    /// hears an event first and leaves the caret where it is
    pub(crate) fn ends(
        mut self,
        icon: Option<Element<'a, M>>,
        button: Option<Element<'a, M>>,
    ) -> Self
    where
        M: 'a,
    {
        (self.has_icon, self.has_button) = (icon.is_some(), button.is_some());
        self.ends = [icon.unwrap_or_else(nothing), button.unwrap_or_else(nothing)];
        self
    }

    /// What its menu offers of its history
    pub(crate) fn history(&self) -> Option<TextMenuHistory<M>> {
        let (can_undo, can_redo) = self.steps?;
        Some(TextMenuHistory {
            can_undo,
            can_redo,
            undo: (self.on_action)(Action::Undo),
            redo: (self.on_action)(Action::Redo),
            read_only: false,
        })
    }

    fn value(&self) -> &str {
        self.edited
            .as_deref()
            .map_or(self.value, |edited| edited.as_str())
    }

    /// It has `edited` in it from now on
    fn holds(&mut self, edited: Rc<Zeroizing<String>>) {
        self.dots = dots(count_of(&edited));
        self.field = field(
            &edited,
            &self.dots,
            self.secrecy,
            &self.placeholder,
            self.is_enabled,
        );
        self.edited = Some(edited);
    }

    /// Whether the window is behind another. A window of the kit's knows, also of a box that
    /// is built while it is; what is in no such window goes by what it hears
    fn is_behind(own: &State) -> bool {
        kit_window::current_frames()
            .map_or(own.window_is_behind, |frames| !frames.presence().focused())
    }

    /// How many characters it has, as a person counts them
    fn count(&self) -> usize {
        self.dots.len()
    }

    /// Where the caret and the other end of the selection are
    fn span(&self, field: &FieldState) -> Span {
        match field.cursor().state(&self.dots) {
            cursor::State::Index(at) => Span::at(at),
            cursor::State::Selection { start, end } => Span {
                anchor: start,
                caret: end,
            },
        }
    }

    /// Where the character `at` begins in what is shown
    fn byte_shown(&self, at: usize) -> usize {
        if self.secrecy.is_hidden() {
            at.min(self.count()) * DOT.len_utf8()
        } else {
            Characters::of(self.value()).byte_at(at)
        }
    }

    /// The words as they are shown, laid out where they are not already. A value that the
    /// application changed while the box was without the focus has nothing selected: what
    /// was selected is not there any more
    fn shape(&self, own: &mut State, field: &mut FieldState) {
        let shown = shown(self.value(), &self.dots, self.secrecy);
        if own.words.content() != &*shown && !field.is_focused() {
            own.keeps = false;
            field.move_cursor_to(self.span(field).caret);
        }
        own.words.update(TextStyle::Interface.plain(&*shown));
    }

    /// `with` in place of the characters `replaced`: the application is told, and what
    /// comes next finds it done. It answers whether anything was changed
    fn edit(
        &mut self,
        own: &mut State,
        field_state: &mut FieldState,
        replaced: Range<usize>,
        with: &str,
        by: By,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let value = self.value();
        let characters = Characters::of(value);
        let (from, to) = (
            characters.byte_at(replaced.start),
            characters.byte_at(replaced.end),
        );
        if from == to && with.is_empty() {
            return false;
        }
        let (head, tail) = (value.get(..from), value.get(to..));
        let new = joined([head.unwrap_or_default(), with, tail.unwrap_or_default()]);
        let after = Span::at(Characters::of(&new).up_to(from + with.len()));
        own.belief.since.before.push(self.span(field_state));
        shell.publish((self.on_action)(Action::Edit(Edit {
            replaced,
            with: Zeroizing::new(with.to_owned()),
            by,
            since: own.belief.since.clone(),
            hidden: self.secrecy != Secrecy::Open,
        })));
        let new = Rc::new(new);
        own.belief.edited = Some(new.clone());
        self.holds(new);
        put(field_state, after);
        own.keeps = false;
        own.is_placed = true;
        frames::redraw(shell, Kind::Change);
        true
    }

    /// `with` in place of what is selected, or where the caret is
    fn put_in(
        &mut self,
        own: &mut State,
        field: &mut FieldState,
        with: &str,
        by: By,
        shell: &mut Shell<'_, M>,
    ) -> bool {
        let selected = self.span(field).range();
        self.edit(own, field, selected, with, by, shell)
    }

    /// What is on the clipboard, as one line
    fn pasted(&self, clipboard: &mut dyn Clipboard) -> Zeroizing<String> {
        let text = clipboard.read(clipboard::Kind::Standard);
        let text = Zeroizing::new(text.unwrap_or_default());
        Zeroizing::new(one_line(&text, self.secrecy.is_secret()))
    }

    /// Copies what is selected. It answers whether something was
    fn copy(&self, field: &FieldState, clipboard: &mut dyn Clipboard) -> bool {
        let selected = self.span(field).range();
        let value = self.value();
        let characters = Characters::of(value);
        let bytes = characters.byte_at(selected.start)..characters.byte_at(selected.end);
        match value.get(bytes) {
            Some(text) if !text.is_empty() && !self.secrecy.is_hidden() => {
                clipboard.write(clipboard::Kind::Standard, text.to_owned());
                true
            }
            _ => false,
        }
    }

    /// The characters that Backspace or Delete takes. Where the words of a secret begin
    /// is not told: by words it is all to that end
    fn deleted(&self, field: &FieldState, forward: bool, by_words: bool) -> Range<usize> {
        let span = self.span(field);
        if span.selects() {
            return span.range();
        }
        let (at, count) = (span.caret, self.count());
        let words = || Value::new(self.value());
        match (forward, by_words, self.secrecy.is_secret()) {
            (false, false, _) => at.saturating_sub(1)..at,
            (false, true, true) => 0..at,
            (false, true, false) => words().previous_start_of_word(at)..at,
            (true, false, _) => at..(at + 1).min(count),
            (true, true, true) => at..count,
            (true, true, false) => at..words().next_end_of_word(at),
        }
    }

    /// Does what a key `asked`, and answers whether the key is the box's
    #[expect(clippy::too_many_arguments, reason = "a widget's `update` has as many")]
    fn act(
        &mut self,
        asked: Asked,
        event: &Event,
        own: &mut State,
        tree: &mut Tree,
        at: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) -> bool
    where
        M: Clone,
    {
        match asked {
            Asked::Nothing => return false,
            Asked::Taken => return true,
            Asked::Publish(action) => shell.publish((self.on_action)(action)),
            Asked::Submit => {
                shell.publish_maybe(&self.on_submit);
                return true;
            }
            Asked::Empty => {
                self.edit(own, field_mut(tree), Edit::ALL, "", By::Other, shell);
                self.lay_out_again(own, tree, renderer);
            }
            Asked::Leave => {
                let field = field_mut(tree);
                put(field, Span::at(self.span(field).caret));
                self.leave(own, field);
                frames::redraw(shell, Kind::Change);
                return false;
            }
            Asked::Move => {
                if let Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. }) = event {
                    // The field goes by what the window said last, which it does not say to
                    // a window that is behind
                    let held = Event::Keyboard(keyboard::Event::ModifiersChanged(*modifiers));
                    let away = mouse::Cursor::Unavailable;
                    self.hand(&held, tree, at, away, renderer, clipboard, shell);
                    self.hand(event, tree, at, away, renderer, clipboard, shell);
                }
            }
            Asked::SelectAll => {
                field_mut(tree).select_range(0, self.count());
                frames::redraw(shell, Kind::Change);
            }
            Asked::Copy => {
                self.copy(field_ref(tree), clipboard);
            }
            Asked::Cut => {
                if self.copy(field_ref(tree), clipboard) {
                    self.typed(own, tree, renderer, "", By::Other, shell);
                }
            }
            Asked::Paste => {
                let text = self.pasted(clipboard);
                self.typed(own, tree, renderer, &text, By::Other, shell);
            }
            Asked::Delete { forward, by_words } => {
                let field = field_mut(tree);
                let range = self.deleted(field, forward, by_words);
                let by = if by_words { By::Other } else { By::Deleted };
                field.focus_here(self.span(field));
                self.edit(own, field, range, "", by, shell);
                self.lay_out_again(own, tree, renderer);
            }
            Asked::Type(text) => {
                let by = By::Typed {
                    space: text.chars().last().is_some_and(char::is_whitespace),
                };
                self.typed(own, tree, renderer, &text, by, shell);
            }
        }
        focus::caret_moved();
        true
    }

    /// `text` put in while the box has the focus: the caret does not blink meanwhile
    fn typed(
        &mut self,
        own: &mut State,
        tree: &mut Tree,
        renderer: &Renderer,
        text: &str,
        by: By,
        shell: &mut Shell<'_, M>,
    ) {
        let field = field_mut(tree);
        field.focus_here(self.span(field));
        self.put_in(own, field, text, by, shell);
        self.lay_out_again(own, tree, renderer);
    }

    /// The field after an edit, which the next event finds as it is now. Its box is the
    /// same, so nothing round it is laid out again
    fn lay_out_again(&mut self, own: &mut State, tree: &mut Tree, renderer: &Renderer) {
        self.shape(own, field_mut(tree));
        let limits = layout::Limits::new(Size::ZERO, own.room);
        let _ = Widget::<(), Paints, Renderer>::layout(&mut self.field, tree, renderer, &limits);
    }

    /// The focus leaves, and what is selected stays
    fn leave(&self, own: &mut State, field: &mut FieldState) {
        own.keeps = self.span(field).selects();
        field.unfocus();
    }

    /// Notes whether the box has the focus, whatever gave it or took it, as an event `comes`
    /// and again as it was heard. The one that lost the focus says so in the same event, and
    /// the one that has it in the next, so that the application hears of the first before
    /// the second, wherever the two stand in the view
    #[expect(clippy::too_many_arguments, reason = "a widget's `update` has as many")]
    fn note_focus(
        &mut self,
        comes: bool,
        own: &mut State,
        tree: &mut Tree,
        at: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) where
        M: Clone,
    {
        let has_focus = field_ref(tree).is_focused();
        if comes && has_focus && std::mem::take(&mut own.is_to_tell) {
            shell.publish_maybe(&self.on_focus);
        }
        if std::mem::replace(&mut own.had_focus, has_focus) == has_focus {
            return;
        }
        if has_focus {
            own.is_to_tell = true;
            frames::redraw(shell, Kind::Change);
            return;
        }
        self.let_go(own, tree, at, renderer, clipboard, shell);
        if !std::mem::take(&mut own.is_to_tell) {
            shell.publish_maybe(&self.on_unfocus);
        }
    }

    /// Ends what only a box with the focus does. The word that an input method has not given
    /// yet was typed, and is put in; the field forgets it. A selection that is being dragged
    /// is as far as it is
    fn let_go(
        &mut self,
        own: &mut State,
        tree: &mut Tree,
        at: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let word = std::mem::take(&mut own.composing);
        if self.is_enabled && !word.is_empty() && self.takes(&word) {
            let by = By::Typed { space: false };
            self.put_in(own, field_mut(tree), &word, by, shell);
            self.lay_out_again(own, tree, renderer);
        }
        let away = mouse::Cursor::Unavailable;
        for ends in [
            Event::InputMethod(input_method::Event::Closed),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ] {
            self.hand(&ends, tree, at, away, renderer, clipboard, shell);
        }
    }

    /// Hands `event` to the field, and takes from it what it asks of the window. It answers
    /// where the field has its caret, if it says so
    #[expect(clippy::too_many_arguments, reason = "a widget's `update` has as many")]
    fn hand(
        &mut self,
        event: &Event,
        tree: &mut Tree,
        at: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) -> Option<Rectangle> {
        let mut said = Vec::new();
        let mut own = Shell::new(&mut said);
        let everywhere = Rectangle::with_size(Size::INFINITE);
        self.field.update(
            tree,
            event,
            at,
            cursor,
            renderer,
            clipboard,
            &mut own,
            &everywhere,
        );
        let caret = match own.input_method() {
            InputMethod::Enabled { cursor, .. } => Some(*cursor),
            InputMethod::Disabled => None,
        };
        match own.input_method_mut() {
            asked if !self.is_enabled => *asked = InputMethod::Disabled,
            // The field says it of dots alone, and an input method learns what it is given
            InputMethod::Enabled { purpose, .. } if self.secrecy.is_secret() => {
                *purpose = input_method::Purpose::Secure;
            }
            _ => {}
        }
        kit_window::forward_status(&own, shell);
        caret
    }

    /// The pointer goes down, over the box or elsewhere. It answers whether that is the
    /// box's
    #[expect(clippy::too_many_arguments, reason = "a widget's `update` has as many")]
    fn pressed(
        &mut self,
        event: &Event,
        over: Option<Point>,
        own: &mut State,
        tree: &mut Tree,
        at: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) -> bool
    where
        M: Clone,
    {
        let had_focus = field_ref(tree).is_focused();
        let is_menu = matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
        );
        let Some(point) = over else {
            if had_focus {
                self.leave(own, field_mut(tree));
                frames::redraw(shell, Kind::Change);
            }
            return false;
        };
        if !self.is_enabled && !had_focus {
            return false;
        }
        let before = self.span(field_ref(tree));
        let inside = mouse::Cursor::Available(into(point, at.bounds()));
        let left = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        if is_menu && self.is_selected(own, before, at, point) {
            field_mut(tree).focus_here(before);
        } else if is_menu {
            self.hand(&left, tree, at, inside, renderer, clipboard, shell);
            let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
            self.hand(&up, tree, at, inside, renderer, clipboard, shell);
        } else {
            self.hand(event, tree, at, inside, renderer, clipboard, shell);
            let field = field_mut(tree);
            let now = self.span(field);
            if had_focus && own.shift_is_held {
                // From where the selection began to the click. A click soon after another
                // selects a word: then to the far end of that
                let (low, high) = (now.range().start, now.range().end);
                let caret = if before.anchor <= low { high } else { low };
                put(
                    field,
                    Span {
                        anchor: before.anchor,
                        caret,
                    },
                );
            }
        }
        own.is_placed = true;
        own.keeps = false;
        if is_menu {
            own.menu_at = Some(point);
            own.clipboard_has_text =
                cosmic::iced::advanced::widget::text::clipboard_has_text(clipboard);
        }
        frames::redraw(shell, Kind::Change);
        true
    }

    /// Whether `point` is on what is selected
    fn is_selected(&self, own: &State, span: Span, at: Layout<'_>, point: Point) -> bool {
        self.selected_boxes(own, span, words_box(at))
            .iter()
            .any(|part| part.x <= point.x && point.x < part.x + part.width)
    }

    /// The boxes of what is selected, in the room `within` of the words
    fn selected_boxes(&self, own: &State, span: Span, within: Rectangle) -> Vec<Rectangle> {
        let range = span.range();
        let end = |at: usize, affinity| (self.byte_shown(at), affinity);
        let (start, stop) = (
            end(range.start, Affinity::After),
            end(range.end, Affinity::Before),
        );
        if !span.selects() {
            return Vec::new();
        }
        (own.words.raw().highlight(0, start, stop).into_iter())
            .filter_map(|part| {
                let part = Rectangle {
                    x: within.x + part.x - own.scrolled,
                    y: within.y,
                    width: part.width,
                    height: within.height,
                };
                part.intersection(&within)
            })
            .collect()
    }

    /// How far the words are moved to the left. The field says where its caret is on the
    /// screen, and the words say where that is in them. Without the focus the field shows
    /// the beginning, and behind another window it says nothing and moves nothing
    fn note_scroll(
        &self,
        own: &mut State,
        field: &FieldState,
        at: Layout<'_>,
        caret: Option<Rectangle>,
    ) {
        let within = words_box(at);
        let words = own.words.raw();
        if let Some(caret) = caret {
            let first = self.byte_shown(self.span(field).range().start);
            let place = words.cursor_position(0, first, field.cursor().affinity());
            let place = place.map_or(0.0, |place| place.x);
            own.scrolled = (within.x + place).floor() - caret.x;
        } else if !field.is_focused() {
            own.scrolled = match words.is_rtl(0) {
                Some(true) => words.min_width() - within.width,
                _ => 0.0,
            };
        }
    }

    /// What assistive technology asks to have in the box in `event`
    #[cfg(feature = "a11y")]
    fn told<'e>(&self, event: &'e Event) -> Option<&'e str> {
        use iced_accessibility::accesskit::{Action, ActionData};
        match event {
            Event::A11y(id, request) if *id == self.id && self.is_enabled => {
                match (request.action, &request.data) {
                    (Action::SetValue, Some(ActionData::Value(value))) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Without the feature the toolkit sends no such event
    #[cfg(not(feature = "a11y"))]
    fn told<'e>(&self, _: &'e Event) -> Option<&'e str> {
        None
    }
}

/// What a text field of the toolkit's can do and has no word for
trait FocusHere {
    /// Has the focus, with the caret at `span`, which is seen from now on: `focus` by
    /// itself puts it at the end
    fn focus_here(&mut self, span: Span);
}

impl FocusHere for FieldState {
    fn focus_here(&mut self, span: Span) {
        self.focus();
        put(self, span);
    }
}

/// `message` published, if there is one
trait PublishMaybe<M> {
    fn publish_maybe(&mut self, message: &Option<M>);
}

impl<M: Clone> PublishMaybe<M> for Shell<'_, M> {
    fn publish_maybe(&mut self, message: &Option<M>) {
        if let Some(message) = message {
            self.publish(message.clone());
        }
    }
}

fn put(field: &mut FieldState, span: Span) {
    if span.selects() {
        field.select_range(span.anchor, span.caret);
    } else {
        field.move_cursor_to(span.caret);
    }
}

fn field_ref(tree: &Tree) -> &FieldState {
    tree.state.downcast_ref::<FieldState>()
}

fn field_mut(tree: &mut Tree) -> &mut FieldState {
    tree.state.downcast_mut::<FieldState>()
}

/// Nothing where an icon or a button would be
fn nothing<'a, M: 'a>() -> Element<'a, M> {
    cosmic::iced::widget::Space::new().into()
}

/// The box of the words in the field, a line high
fn words_box(field: Layout<'_>) -> Rectangle {
    let words = field.children().next();
    words.map_or_else(|| field.bounds(), |words| words.bounds())
}

/// The point of `bounds` nearest to `point`: a press on the box's edge is one on the
/// words nearest to it
fn into(point: Point, bounds: Rectangle) -> Point {
    // The far edges are outside
    let nearest = |at: f32, from: f32, long: f32| at.min(from + long - 1.0).max(from);
    Point::new(
        nearest(point.x, bounds.x, bounds.width),
        nearest(point.y, bounds.y, bounds.height),
    )
}

const DOT: char = '•';

fn dots(count: usize) -> Value {
    Value::new(&String::from(DOT).repeat(count))
}

fn shown<'v>(value: &'v str, dots: &Value, secrecy: Secrecy) -> Cow<'v, str> {
    match secrecy.is_hidden() {
        true => Cow::Owned(dots.to_string()),
        false => Cow::Borrowed(value),
    }
}

/// Iced's field over what is shown of `value`
fn field(value: &str, dots: &Value, secrecy: Secrecy, placeholder: &str, enabled: bool) -> Field {
    let style = TextStyle::Interface;
    TextInput::new(placeholder, &shown(value, dots, secrecy))
        .secure(secrecy.is_hidden())
        .on_input_maybe(enabled.then_some(|_| ()))
        .size(style.size())
        .line_height(style.line_height())
        .font(style.font())
        .padding([control_line_inset(), 0.0])
        .width(Length::Fill)
}

/// `text` as one line: a new line or a tab between two words is a space, and what is at
/// its end is nothing. A secret has no words, so there it is left out
fn one_line(text: &str, is_secret: bool) -> String {
    let text = text.trim_end_matches(['\n', '\r']);
    let mut line = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // One new line, in the way of Windows
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' | '\t' if !is_secret => line.push(' '),
            c if c.is_control() => {}
            c => line.push(c),
        }
    }
    line
}

/// The box as an operation finds it: the focus, and the caret
struct Stop<'s> {
    own: &'s mut State,
    field: &'s mut FieldState,
    span: Span,
    count: usize,
    /// What it says is in it. Never a secret
    text: &'s str,
}

impl operation::Focusable for Stop<'_> {
    fn is_focused(&self) -> bool {
        self.field.is_focused()
    }

    /// Where the caret was, with what was selected. It is at the end in a box in which it
    /// never was
    fn focus(&mut self) {
        if self.field.is_focused() {
            return;
        }
        let span = match self.own.is_placed {
            true => self.span,
            false => Span::at(self.count),
        };
        self.field.focus_here(span);
        self.own.is_placed = true;
        self.own.keeps = false;
    }

    fn unfocus(&mut self) {
        if self.field.is_focused() {
            self.own.keeps = self.span.selects();
            self.field.unfocus();
        }
    }
}

impl Stop<'_> {
    fn put(&mut self, anchor: usize, caret: usize) {
        self.own.is_placed = true;
        self.span = Span {
            anchor: anchor.min(self.count),
            caret: caret.min(self.count),
        };
        put(self.field, self.span);
    }
}

impl operation::TextInput for Stop<'_> {
    fn text(&self) -> &str {
        self.text
    }
    fn move_cursor_to_front(&mut self) {
        self.put(0, 0);
    }
    fn move_cursor_to_end(&mut self) {
        self.put(self.count, self.count);
    }
    fn move_cursor_to(&mut self, position: usize) {
        self.put(position, position);
    }
    fn select_all(&mut self) {
        self.put(0, self.count);
    }
    fn select_range(&mut self, start: usize, end: usize) {
        self.put(start, end);
    }
}

/// The parts of the box: the field, the icon and the button
fn parts(layout: Layout<'_>) -> Option<[Layout<'_>; 3]> {
    let mut parts = layout.children();
    Some([parts.next()?, parts.next()?, parts.next()?])
}

impl<M: Clone> Widget<M, Theme, Renderer> for TextEntry<'_, M> {
    fn id(&self) -> Option<Id> {
        Some(self.id.clone())
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        // A box shown anew does not go where the caret was before
        tree::State::new(State {
            belief: Belief::of(self.view, self.place),
            ..State::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        let field: &dyn Widget<(), Paints, Renderer> = &self.field;
        vec![Tree::new(field), ends_tree(&self.ends)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        let [field, ends] = tree.children.as_mut_slice() else {
            tree.children = self.children();
            return;
        };
        let own = tree.state.downcast_mut::<State>();
        let mut caret = None;
        if own.belief.view != self.view {
            caret = own.belief.answered(self.place);
            own.belief = Belief::of(self.view, self.place);
        } else if let Some(edited) = own.belief.edited.clone() {
            // The same view, laid out again: the application has not answered
            self.holds(edited);
        }
        field.diff(&mut self.field as &mut dyn Widget<(), Paints, Renderer>);
        ends.diff_children(&mut self.ends);
        if let Some(span) = caret {
            own.is_placed = true;
            own.keeps = false;
            put(field_mut(field), span);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let high = control_height();
        let own = Size::new(self.own_width.pixels(), high);
        let size = limits.resolve(Length::Fill, Length::Shrink, own);
        let [field, ends] = tree.children.as_mut_slice() else {
            return layout::Node::new(size);
        };
        // An icon and a button have a square each at their end
        let room = |is_there| if is_there { high } else { SPACE_XS };
        let (before, after) = (room(self.has_icon), room(self.has_button));
        let state = tree.state.downcast_mut::<State>();
        state.room = Size::new((size.width - before - after).max(0.0), high);
        self.shape(state, field_mut(field));
        let inside = layout::Limits::new(Size::ZERO, state.room);
        let field =
            Widget::<(), Paints, Renderer>::layout(&mut self.field, field, renderer, &inside)
                .move_to(Point::new(before, 0.0));
        let square = Size::new(high, high);
        let mut nodes = vec![field];
        let places = [0.0, size.width - high];
        for ((end, tree), x) in (self.ends.iter_mut().zip(&mut ends.children)).zip(places) {
            let limits = layout::Limits::new(Size::ZERO, square);
            let node = end.as_widget_mut().layout(tree, renderer, &limits);
            nodes.push(
                node.align(Alignment::Center, Alignment::Center, square)
                    .translate(Vector::new(x, 0.0)),
            );
        }
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let bounds = layout.bounds();
        let mut is = IsControl::that(self.is_enabled);
        operation.custom(Some(&self.id), bounds, &mut is);
        let ([field, ends], Some([_, _, button_at])) =
            (tree.children.as_mut_slice(), parts(layout))
        else {
            return;
        };
        let field = field_mut(field);
        if self.is_enabled || field.is_focused() {
            let text = match self.secrecy {
                Secrecy::Open if !self.value().is_empty() => self.value(),
                _ => &self.placeholder,
            };
            let mut stop = Stop {
                span: self.span(field),
                own: tree.state.downcast_mut::<State>(),
                field,
                count: self.count(),
                text,
            };
            operation.text_input(Some(&self.id), bounds, &mut stop);
            operation.focusable(Some(&self.id), bounds, &mut stop);
        }
        if let ([_, button], [_, tree]) = (&mut self.ends, ends.children.as_mut_slice()) {
            let button = button.as_widget_mut();
            button.operate(tree, button_at, renderer, operation);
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
        // Another widget may have taken the event. Then it is not the box's to act on; what
        // it says of the pointer and the window is as true as ever
        let free = !shell.is_event_captured();
        let ([field, ends], Some([at, _, button_at])) =
            (tree.children.as_mut_slice(), parts(layout))
        else {
            return;
        };
        if let ([_, button], [_, tree]) = (&mut self.ends, ends.children.as_mut_slice()) {
            button.as_widget_mut().update(
                tree, event, button_at, cursor, renderer, clipboard, shell, viewport,
            );
        }
        let is_the_buttons = free && shell.is_event_captured();
        let own = tree.state.downcast_mut::<State>();
        self.note_focus(true, own, field, at, renderer, clipboard, shell);
        let is_focused = field_ref(field).is_focused();
        let over = (cursor.position_over(layout.bounds())).filter(|_| free);
        match event {
            _ if is_the_buttons => return,
            Event::Keyboard(keyboard::Event::ModifiersChanged(held)) => {
                own.shift_is_held = held.shift();
                self.hand(event, field, at, cursor, renderer, clipboard, shell);
            }
            Event::Keyboard(key) => {
                if is_focused && free {
                    let asked = self.asked(own, key);
                    if self.act(asked, event, own, field, at, renderer, clipboard, shell) {
                        shell.capture_event();
                    }
                }
            }
            Event::InputMethod(input_method::Event::Commit(text)) => {
                own.composing = Zeroizing::default();
                if is_focused && free {
                    let typed: String = text.chars().filter(|c| !c.is_control()).collect();
                    if self.is_enabled && self.takes(&typed) {
                        let typed = Asked::Type(typed);
                        self.act(typed, event, own, field, at, renderer, clipboard, shell);
                    }
                    shell.capture_event();
                }
            }
            Event::InputMethod(said) => {
                own.composing = match said {
                    input_method::Event::Preedit(word, _) if is_focused => word.clone().into(),
                    _ => Zeroizing::default(),
                };
                self.hand(event, field, at, cursor, renderer, clipboard, shell);
            }
            Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left | mouse::Button::Right,
            ))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if self.pressed(event, over, own, field, at, renderer, clipboard, shell) {
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::Unfocused) => {
                own.window_is_behind = true;
                self.hand(event, field, at, cursor, renderer, clipboard, shell);
                // The button comes up over another window, which alone is told
                let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
                self.hand(&up, field, at, cursor, renderer, clipboard, shell);
                frames::redraw(shell, Kind::Change);
            }
            Event::Window(window::Event::RedrawRequested(_)) => {
                if Self::is_behind(own) {
                    // The focus may have come since, and the field takes the window with it
                    let behind = Event::Window(window::Event::Unfocused);
                    self.hand(&behind, field, at, cursor, renderer, clipboard, shell);
                }
                // The field says where its caret is and then moves the words to it, so
                // where they are now is what it says the second time
                self.hand(event, field, at, cursor, renderer, clipboard, shell);
                let caret = self.hand(event, field, at, cursor, renderer, clipboard, shell);
                self.note_scroll(own, field_ref(field), at, caret);
            }
            _ => {
                if let Event::Window(window::Event::Focused) = event {
                    own.window_is_behind = false;
                }
                if let Some(text) = self.told(event) {
                    let text = Zeroizing::new(one_line(text, self.secrecy.is_secret()));
                    self.edit(own, field_mut(field), Edit::ALL, &text, By::Other, shell);
                    self.lay_out_again(own, field, renderer);
                    shell.capture_event();
                } else {
                    self.hand(event, field, at, cursor, renderer, clipboard, shell);
                }
            }
        }
        self.note_focus(false, own, field, at, renderer, clipboard, shell);
        let hovered = self.is_enabled && cursor.is_over(layout.bounds());
        if std::mem::replace(&mut own.hovered, hovered) != hovered {
            frames::redraw(shell, Kind::Change);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let ([field, ends], Some([_, _, button_at])) = (tree.children.as_slice(), parts(layout))
        else {
            return mouse::Interaction::default();
        };
        if let ([_, button], [_, tree]) = (&self.ends, ends.children.as_slice())
            && self.has_button
            && cursor.is_over(button_at.bounds())
        {
            let button = button.as_widget();
            return button.mouse_interaction(tree, button_at, cursor, viewport, renderer);
        }
        let works = self.is_enabled || field_ref(field).is_focused();
        match works && cursor.is_over(layout.bounds()) {
            true => mouse::Interaction::Text,
            false => mouse::Interaction::default(),
        }
    }

    /// The fill and the contour, the icon and the button, and the words. The contour is
    /// drawn inwards, so nothing moves as it gets thicker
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
        let ([field, ends], Some([at, icon_at, button_at])) =
            (tree.children.as_slice(), parts(layout))
        else {
            return;
        };
        let own = tree.state.downcast_ref::<State>();
        let (state, bounds) = (field_ref(field), layout.bounds());
        let is_focused = state.is_focused();
        let is = match (is_focused, self.is_enabled && cursor.is_over(bounds)) {
            (true, _) => look::State::Focused,
            (false, true) => look::State::Hovered,
            (false, false) => look::State::Rest,
        };
        let is_behind = Self::is_behind(own);
        let look = Look::normal().behind(is_behind);
        let (mut border, mut fill) = (look.border(theme, is), look::page(theme));
        if let Some(meaning) = self.meaning.filter(|_| self.is_enabled) {
            let tones = crate::meaning::tones(meaning, fill, theme);
            border.width = look.border(theme, look::State::Focused).width;
            (border.color, fill) = (tones.contour, tones.fill);
        }
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border,
                snap: true,
                ..renderer::Quad::default()
            },
            fill,
        );
        let faded = look::disabled_text(theme);
        let words = match self.is_enabled {
            true => theme.cosmic().on_bg_color().into(),
            false => faded,
        };
        let inner = renderer::Style {
            text_color: words,
            icon_color: words,
            ..*style
        };
        let places = [icon_at, button_at];
        for ((end, tree), at) in self.ends.iter().zip(&ends.children).zip(places) {
            let end = end.as_widget();
            end.draw(tree, renderer, theme, &inner, at, cursor, viewport);
        }

        let span = self.span(state);
        let selects = span.selects() && (is_focused || own.keeps);
        let shows_a_caret = is_focused && !is_behind && !selects;
        if own.words.content().is_empty() || shows_a_caret {
            let paints = Paints {
                words,
                placeholder: match self.is_enabled {
                    true => placeholder(theme),
                    false => faded,
                },
            };
            let field: &dyn Widget<(), Paints, Renderer> = &self.field;
            let style = renderer::Style::default();
            let tree = &tree.children;
            if let Some(tree) = tree.first() {
                field.draw(tree, renderer, &paints, &style, at, cursor, viewport);
            }
            return;
        }
        let within = words_box(at);
        let place = Point::new(within.x - own.scrolled, within.y);
        let paragraph = own.words.raw();
        renderer.fill_paragraph(paragraph, place, words, at.bounds());
        if !selects {
            return;
        }
        let (selected_fill, selected) = match is_focused && !is_behind {
            true => kept::selection_colours(theme, words),
            false => kept::kept_selection_colours(theme, words, fill),
        };
        for part in self.selected_boxes(own, span, within) {
            // Over the words in their own colour
            renderer.with_layer(part, |renderer| {
                let quad = renderer::Quad {
                    bounds: part,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, selected_fill);
                renderer.fill_paragraph(paragraph, place, selected, part);
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        // The button's tip
        let [_, _, button_at] = parts(layout)?;
        let [_, button] = &mut self.ends;
        let tree = tree.children.get_mut(1)?.children.get_mut(1)?;
        let button = button.as_widget_mut();
        button.overlay(tree, button_at, renderer, viewport, translation)
    }

    /// The box, with what it is called, what is in it, and what stands under it. Of a
    /// secret it says that it is one, shown or not, and never what it is
    #[cfg(feature = "a11y")]
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        use iced_accessibility::accesskit::{Action, Invalid, Node, Rect, Role};
        use iced_accessibility::{A11yNode, A11yTree};
        let bounds = layout.bounds();
        let mut node = Node::new(match self.secrecy.is_secret() {
            true => Role::PasswordInput,
            false => Role::TextInput,
        });
        node.set_bounds(Rect::new(
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.x + bounds.width),
            f64::from(bounds.y + bounds.height),
        ));
        if let Some(name) = &self.called {
            node.set_label(&**name);
        }
        if !self.secrecy.is_secret() {
            node.set_value(self.value());
        }
        if !self.placeholder.is_empty() {
            node.set_placeholder(&*self.placeholder);
        }
        if let Some(description) = &self.description {
            node.set_description(description.clone());
        }
        if self.is_enabled {
            // Not `Focus`: the toolkit carries it out for no widget, and nothing is offered
            // that is not done
            node.add_action(Action::SetValue);
            if self.meaning == Some(Meaning::Failure) {
                node.set_invalid(Invalid::True);
            }
        } else {
            node.set_disabled();
        }
        let button = parts(layout).and_then(|[_, _, at]| {
            let [_, button] = &self.ends;
            let tree = tree.children.get(1)?.children.get(1)?;
            Some(button.as_widget().a11y_nodes(at, tree, cursor))
        });
        A11yTree::node_with_child_tree(
            A11yNode::new(node, self.id.clone()),
            button.unwrap_or_default(),
        )
    }
}

/// The icon's tree and the button's, in one of their own
fn ends_tree<M>(ends: &[Element<'_, M>; 2]) -> Tree {
    Tree {
        children: ends.iter().map(Tree::new).collect(),
        ..Tree::empty()
    }
}

/// The colour of a placeholder: the theme's for a text field
fn placeholder(theme: &Theme) -> Color {
    use cosmic::widget::text_input::StyleSheet;
    theme
        .active(&cosmic::theme::TextInput::Default)
        .placeholder_color
}

impl<M: Clone> TextMenuTarget<M> for TextEntry<'_, M> {
    /// It draws no menu of its own
    fn use_external_text_menu(&mut self) {}

    fn take_text_menu_request(&self, tree: &mut Tree) -> Option<Point> {
        tree.state.downcast_mut::<State>().menu_at.take()
    }

    fn text_menu_context(&self, tree: &Tree) -> TextMenuContext {
        let field = tree.children.first().map(field_ref);
        TextMenuContext {
            kind: match self.is_enabled && field.is_some() {
                true => TextKind::Editable,
                false => TextKind::ReadOnlyInput,
            },
            secure: self.secrecy.is_hidden(),
            has_selection: field.is_some_and(|field| self.span(field).selects()),
            has_text: field.is_some() && self.count() > 0,
            clipboard_has_text: tree.state.downcast_ref::<State>().clipboard_has_text,
        }
    }

    fn execute_text_menu_action(
        &mut self,
        tree: &mut Tree,
        action: TextAction,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let Some(field) = tree.children.first_mut().map(field_mut) else {
            return;
        };
        let own = tree.state.downcast_mut::<State>();
        match action {
            TextAction::Copy => {
                self.copy(field, clipboard);
            }
            TextAction::Cut if self.is_enabled => {
                if self.copy(field, clipboard) {
                    self.put_in(own, field, "", By::Other, shell);
                }
            }
            TextAction::Paste if self.is_enabled => {
                let text = self.pasted(clipboard);
                self.put_in(own, field, &text, By::Other, shell);
            }
            TextAction::SelectAll => field.select_range(0, self.count()),
            TextAction::Cut | TextAction::Paste => return,
        }
        focus::caret_moved();
        // No renderer is at hand to lay the field out again with
        shell.invalidate_layout();
        frames::redraw(shell, Kind::Change);
    }
}

impl<'a, M: Clone + 'a> From<TextEntry<'a, M>> for Element<'a, M> {
    fn from(entry: TextEntry<'a, M>) -> Self {
        Element::new(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Iced's field would draw dots of a secret that it is given too, and keep a copy of it.
    #[test]
    fn iceds_field_is_given_dots_for_a_hidden_secret() {
        let given = |shown| {
            let secrecy = Secrecy::Secret { shown };
            super::shown("willow", &dots(count_of("willow")), secrecy).into_owned()
        };
        assert_eq!(given(false), "••••••");
        assert_eq!(given(true), "willow");
    }
}
