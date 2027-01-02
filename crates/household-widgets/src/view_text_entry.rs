// SPDX-License-Identifier: GPL-3.0-only

//! The text entry as a part of a view: the kit's own box (`crate::text_entry`), with its
//! menu, and with the line under it. [`SearchBox`](super::SearchBox) is the same box.

use super::{
    Beside, Icon, IconButton, IntoPart, Leaf, Meaning, Mistake, Part, Reason, TextStyle, TipText,
    Unmeasured, Value, Width, column, leaf, measures, unnamed,
};
use crate::Undoable;
use crate::forward::untold;
use crate::layout::Level;
use crate::look::{self, Look};
use crate::reading::read;
use crate::short_text_box::{Action, PasswordBox, Place, ShortTextBox};
use crate::spacing::Kind;
use crate::surface::Corners;
use crate::text_entry::{self, Secrecy};
use crate::text_menu::{TextMenuWords, text_menu};
use cosmic::Element;
use cosmic::iced::advanced::widget::Id;
use std::borrow::Cow;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A box that a line is typed into: an address, a name, a password.
///
/// The application keeps what is in it, a [`ShortTextBox`], and is sent what is done to it
/// ([`Action`]), to do with [`ShortTextBox::perform`]. Undo and Redo are among that, by the
/// keys and in the menu, which the box always has.
///
/// ```
/// use household_widgets::ShortTextBox;
/// use household_widgets::short_text_box::Action;
/// use household_widgets::view::{IntoPart, Part, Status, TextEntry};
///
/// #[derive(Clone)]
/// enum Message {
///     Address(Action),
///     Connect,
/// }
///
/// fn address<'a>(typed: &'a ShortTextBox, problem: Option<&str>) -> Part<'a, Message> {
///     TextEntry::new(typed, Message::Address)
///         .placeholder("server.example.org")
///         .status(problem.map(Status::failure))
///         .on_submit(Message::Connect)
///         .called("Address")
/// }
/// ```
///
/// **What it is called** is said on the part ([`IntoPart::called`]), or by the title of the
/// setting's row that it stands in. A placeholder is an example, and no name.
///
/// **A secret** is kept in a [`PasswordBox`], and [`secret`](Self::secret) takes nothing
/// else: it is dots, it has no Undo, and is never told to assistive technology. It cannot be
/// copied while it is dots; one that is [`shown`](Self::shown) can, as anything that is
/// read. An ordinary box cannot be shown as a secret, which would keep the steps of it:
///
/// ```compile_fail,E0308
/// use household_widgets::ShortTextBox;
/// use household_widgets::view::TextEntry;
///
/// let typed: ShortTextBox = ShortTextBox::new();
/// let entry = TextEntry::secret(&typed, |action| action);
/// ```
///
/// and only a secret is shown or not:
///
/// ```compile_fail,E0599
/// use household_widgets::ShortTextBox;
/// use household_widgets::view::TextEntry;
///
/// let typed: ShortTextBox = ShortTextBox::new();
/// let entry = TextEntry::new(&typed, |action| action).shown(true);
/// ```
///
/// **Enter** sends [`on_submit`](Self::on_submit) once for each time it is pressed, however
/// long it is held. **Escape** lets go of the box, and is the application's too. With Ctrl,
/// Alt or Super they are not the box's.
///
/// **In size** it is a control high, and takes the width it is given; it is squeezed no
/// further than [`measures::ENTRY`], and what does not fit is scrolled sideways. A paste of
/// several lines is one line.
///
/// **It keeps its caret and its selection by its name**, as every part does
/// ([`IntoPart::named`]), and with no name by its place in what holds it.
pub struct TextEntry<'a, Message, Held = Plain> {
    entry: Entry<'a, Message>,
    helper: Option<String>,
    status: Option<Status>,
    held: PhantomData<Held>,
}

/// A [`TextEntry`] of what anybody may read.
pub enum Plain {}

/// A [`TextEntry`] of a secret.
pub enum Secret {}

/// How it stands with what is in a box: well, doubtful or wrong, in words. It gives the box
/// its colours, and its words stand under the box. A colour alone would tell nothing to a
/// person who does not see it, so there is no status without words:
///
/// ```compile_fail,E0061
/// use household_widgets::view::Status;
///
/// let status = Status::failure();
/// ```
///
/// Words with nothing in them are a mistake that
/// [`View::problems`](super::View::problems) reports ([`Mistake::StatusWithNoWords`]).
#[derive(Clone, Debug, PartialEq, Eq, Value)]
pub struct Status {
    meaning: Meaning,
    words: String,
}

impl Status {
    /// It is right, as `words` say.
    pub fn success(words: impl Into<String>) -> Self {
        Self::new(Meaning::Success, words)
    }

    /// It can be so, and may not be what was meant.
    pub fn warning(words: impl Into<String>) -> Self {
        Self::new(Meaning::Warning, words)
    }

    /// It cannot be so, and `words` say what is wrong.
    pub fn failure(words: impl Into<String>) -> Self {
        Self::new(Meaning::Failure, words)
    }

    fn new(meaning: Meaning, words: impl Into<String>) -> Self {
        let words = words.into();
        Self { meaning, words }
    }

    pub(super) fn mistake(&self) -> Option<Mistake> {
        (self.words.trim().is_empty()).then_some(Mistake::StatusWithNoWords)
    }
}

impl<'a, Message> TextEntry<'a, Message> {
    /// The box that shows `typed`, and sends `on_action` of what is done to it.
    pub fn new<P: Clone>(
        typed: &'a ShortTextBox<P>,
        on_action: impl Fn(Action) -> Message + 'a,
    ) -> Self {
        Self::of(Entry::new(typed, Rc::new(on_action)))
    }
}

impl<'a, Message> TextEntry<'a, Message, Secret> {
    /// The box of the secret `typed`, as dots.
    pub fn secret(typed: &'a PasswordBox, on_action: impl Fn(Action) -> Message + 'a) -> Self {
        Self::of(Entry::secret(typed, Rc::new(on_action)))
    }

    /// Whether the secret can be read, for as long as the application says so: a password
    /// that was made for a person, or that they asked to see
    /// ([`button`](Self::button)). It is a secret all the same.
    pub fn shown(mut self, shown: bool) -> Self {
        self.entry.held.0.secrecy = Secrecy::Secret { shown };
        self
    }
}

impl<'a, Message, Held> TextEntry<'a, Message, Held> {
    fn of(entry: Entry<'a, Message>) -> Self {
        Self {
            entry,
            helper: None,
            status: None,
            held: PhantomData,
        }
    }

    /// What stands in the box while it is empty: an example of what belongs there.
    pub fn placeholder(mut self, words: impl Into<Cow<'a, str>>) -> Self {
        self.entry.placeholder = Unmeasured(words.into());
        self
    }

    /// A line under the box that helps to fill it.
    pub fn helper(mut self, words: impl Into<String>) -> Self {
        self.helper = Some(words.into());
        self
    }

    /// How it stands with what is in the box, or nothing. Its words are in the place of the
    /// [`helper`](Self::helper)'s while there are any.
    pub fn status(mut self, status: impl Into<Option<Status>>) -> Self {
        self.status = status.into();
        self
    }

    /// Nothing can be typed now, for `reason`, which its tip says. The reason is as an
    /// [`ActionButton`](super::ActionButton)'s
    /// ([`ActionButton::disabled`](super::ActionButton::disabled)). Where the caret is in
    /// the box it stays, and the person goes on there when the box is enabled again.
    pub fn disabled(mut self, reason: impl Into<Reason>) -> Self {
        self.entry.reason = Unmeasured(reason.into());
        self
    }

    /// Only the characters that `accepts` takes are typed: a port has no letters. What is
    /// typed with another in it is refused as it comes, and not after the application has
    /// answered, which is too late for the next. What is pasted comes whole, and is the
    /// application's to judge.
    pub fn accepts(mut self, accepts: fn(char) -> bool) -> Self {
        self.entry.accepts = Unmeasured(Some(accepts));
        self
    }

    /// Enter sends `message`. Without this Enter is not the box's, and goes on: to a form's
    /// or a dialog's main button.
    pub fn on_submit(mut self, message: Message) -> Self {
        self.entry.sends.0.on_submit = Some(message);
        self
    }

    /// `message` is sent when the box has the focus, whatever gave it: a press, Tab, the
    /// application. What lost it says so before.
    pub fn on_focus(mut self, message: Message) -> Self {
        self.entry.sends.0.on_focus = Some(message);
        self
    }

    /// `message` is sent when the focus has gone from the box, whatever took it.
    pub fn on_unfocus(mut self, message: Message) -> Self {
        self.entry.sends.0.on_unfocus = Some(message);
        self
    }

    /// Known to the toolkit's operations by `id`, so that an application can put the focus
    /// in it.
    pub fn id(mut self, id: Id) -> Self {
        self.entry.id = Unmeasured(Some(id));
        self
    }

    /// Nothing but its words is seen while it is at rest, for what is mostly read and is
    /// edited where it stands: the words of a comment. Pointed at, with the focus, or with a
    /// [`status`](Self::status), it is as any other box; its size and the place of its words
    /// are the same throughout, and so is what the keyboard and assistive technology meet.
    /// It has a [`placeholder`](Self::placeholder), as nothing of it is seen while it is
    /// empty otherwise ([`Mistake::EmptyBoxNotSeen`]).
    /// A box of several lines has it by
    /// [`Look::borderless_at_rest`](crate::text_box::Look::borderless_at_rest).
    pub fn borderless_at_rest(mut self) -> Self {
        self.entry.look = Unmeasured(Look::borderless_at_rest());
        self
    }

    /// An icon before what is typed.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.entry.icon = Unmeasured(Some(icon));
        self
    }

    /// A button in the box, after what is typed: to show a secret, to choose a file. A
    /// press on it leaves the caret where it is.
    pub fn button(mut self, button: impl Into<Option<IconButton<Message>>>) -> Self {
        self.entry.button = Unmeasured(button.into());
        self
    }

    /// The words of its menu, in place of the kit's English ones.
    pub fn menu(mut self, words: &TextMenuWords) -> Self {
        self.entry.menu = Unmeasured(words.clone());
        self
    }

    /// The box, which knows what is said under it, and the line that says it
    fn said(mut self) -> (Entry<'a, Message>, Option<Under>) {
        // What was said of it is as true while it is disabled, and calls for nothing
        let is_enabled = !self.entry.reason.0.disables();
        let meaning = (self.status.as_ref()).map(|status| status.meaning);
        let meaning = meaning.filter(|_| is_enabled);
        self.entry.meaning = Unmeasured(meaning);
        let under = Under::of(self.helper, self.status).map(|under| Under { meaning, ..under });
        self.entry.under = Unmeasured(under.as_ref().map(|under| under.words.clone()));
        (self.entry, under)
    }
}

impl<'a, Message: Clone + 'static, Held> From<TextEntry<'a, Message, Held>> for Part<'a, Message> {
    fn from(entry: TextEntry<'a, Message, Held>) -> Self {
        let mistake = entry.status.as_ref().and_then(Status::mistake);
        let reason = entry.entry.reason.0.clone();
        let (entry, under) = entry.said();
        // A column also of the box alone: the box stays where it is as words come and go
        let under = under.map(leaf);
        column(
            Kind::RowList,
            [leaf(entry).an_entry()].into_iter().chain(under),
        )
        .telling(move |said| {
            let said = said.as_ref().and_then(TipText::words);
            Some(TipText::lines([said, reason.words()]))
        })
        .mistaken(mistake)
    }
}

/// The box alone, for a test of it by itself
#[cfg(test)]
impl<'a, Message: Clone + 'static, Held> From<TextEntry<'a, Message, Held>>
    for Element<'a, Message>
{
    fn from(entry: TextEntry<'a, Message, Held>) -> Self {
        entry.said().0.view(Level::Preferred)
    }
}

impl<'a, Message: Clone + 'static, Held> IntoPart<'a, Message> for TextEntry<'a, Message, Held> {
    fn into_part(self) -> Part<'a, Message> {
        self.into()
    }
}

/// The line under a box or another control: how it stands with it, or else what helps
#[derive(Value)]
pub(super) struct Under {
    pub(super) words: String,
    meaning: Option<Meaning>,
    /// Assistive technology reads it where it stands, and not as the control's own
    is_read: bool,
}

impl Under {
    pub(super) fn of(helper: Option<String>, status: Option<Status>) -> Option<Self> {
        let (words, meaning) = match status {
            Some(status) => (status.words, Some(status.meaning)),
            None => (helper?, None),
        };
        Some(Self {
            words,
            meaning,
            is_read: false,
        })
    }

    /// This line in a form, where it is read as it stands there, whatever it is under
    pub(super) fn read(self) -> Self {
        Self {
            is_read: true,
            ..self
        }
    }
}

impl<'a, Message: 'a> Leaf<'a, Message> for Under {
    fn view(&self, _: Level) -> Element<'a, Message> {
        let words = TextStyle::Caption.text(self.words.clone());
        let words: Element<'a, Message> = read(words, self.words.clone());
        let words: Element<'a, Message> = match self.is_read {
            true => words,
            false => untold(words),
        };
        match self.meaning {
            Some(meaning) => crate::meaning::tinted(meaning, crate::surface::Ground::here(), words),
            None => words,
        }
    }

    fn width(&self) -> Width {
        Width::wrapping_text()
    }
}

/// What makes the message for an action.
type OnAction<'a, Message> = Rc<dyn Fn(Action) -> Message + 'a>;

/// Whether a character may be typed
type Accepts = fn(char) -> bool;

/// What is in the box, as the application has it
#[derive(Clone, Copy)]
struct Typed<'a> {
    value: &'a str,
    secrecy: Secrecy,
    place: Place,
    /// Which view of the application's this is from
    view: u64,
    /// Whether there is something to undo and to redo; nothing where no steps are kept
    steps: Option<(bool, bool)>,
}

/// Each time that an application says a box it is another view of it
fn next_view() -> u64 {
    static VIEWS: AtomicU64 = AtomicU64::new(1);
    VIEWS.fetch_add(1, Ordering::Relaxed)
}

/// What the box sends
struct Sends<'a, Message> {
    on_action: OnAction<'a, Message>,
    on_submit: Option<Message>,
    on_focus: Option<Message>,
    on_unfocus: Option<Message>,
}

/// The box as a leaf. **Nothing of it is part of its size**, which is a control's height and
/// the width that it is given, and so its value is only whose box it is: what is typed is
/// not hashed, a secret among it, and no letter has the view measured again.
#[derive(Value)]
pub(super) struct Entry<'a, Message> {
    /// Whether it is a search box, which is no narrower than one
    searches: bool,
    held: Unmeasured<Typed<'a>>,
    sends: Unmeasured<Sends<'a, Message>>,
    placeholder: Unmeasured<Cow<'a, str>>,
    reason: Unmeasured<Reason>,
    meaning: Unmeasured<Option<Meaning>>,
    look: Unmeasured<Look>,
    /// What stands under the box
    under: Unmeasured<Option<String>>,
    accepts: Unmeasured<Option<Accepts>>,
    id: Unmeasured<Option<Id>>,
    icon: Unmeasured<Option<Icon>>,
    button: Unmeasured<Option<IconButton<Message>>>,
    menu: Unmeasured<TextMenuWords>,
}

impl<'a, Message> Entry<'a, Message> {
    fn new<P: Clone>(typed: &'a ShortTextBox<P>, on_action: OnAction<'a, Message>) -> Self {
        let held = Typed {
            value: typed.value(),
            secrecy: match typed.is_sensitive() {
                true => Secrecy::Sensitive,
                false => Secrecy::Open,
            },
            place: typed.place,
            view: next_view(),
            steps: Some((typed.can_undo(), typed.can_redo())),
        };
        Self::of(held, on_action)
    }

    fn secret(typed: &'a PasswordBox, on_action: OnAction<'a, Message>) -> Self {
        let held = Typed {
            value: typed.value(),
            secrecy: Secrecy::Secret { shown: false },
            place: typed.place,
            view: next_view(),
            steps: None,
        };
        Self::of(held, on_action)
    }

    fn of(held: Typed<'a>, on_action: OnAction<'a, Message>) -> Self {
        Self {
            searches: false,
            held: Unmeasured(held),
            sends: Unmeasured(Sends {
                on_action,
                on_submit: None,
                on_focus: None,
                on_unfocus: None,
            }),
            placeholder: Unmeasured(Cow::Borrowed("")),
            reason: Unmeasured(Reason::default()),
            meaning: Unmeasured(None),
            look: Unmeasured(Look::normal()),
            under: Unmeasured(None),
            accepts: Unmeasured(None),
            id: Unmeasured(None),
            icon: Unmeasured(None),
            button: Unmeasured(None),
            menu: Unmeasured(TextMenuWords::default()),
        }
    }

    /// The box of a search for `typed`: with a magnifier, and while something is typed a
    /// button that clears it, which Escape does too
    pub(super) fn search<P: Clone>(
        typed: &'a ShortTextBox<P>,
        placeholder: Cow<'a, str>,
        on_action: OnAction<'a, Message>,
    ) -> Self
    where
        Message: Clone,
    {
        let clear = (!typed.is_empty()).then(|| on_action(typed.emptied()));
        let mut entry = Self::new(typed, on_action);
        entry.searches = true;
        entry.placeholder = Unmeasured(placeholder);
        let magnifier = cosmic::widget::icon::from_name("system-search-symbolic");
        entry.icon = Unmeasured(Some(Icon::silent(magnifier)));
        // As every cross of the kit's. The themes' `edit-clear` is a key of the keyboard
        let cross = cosmic::widget::icon::from_name("window-close-symbolic");
        let button = |clear| IconButton::new(cross, "Clear", clear);
        entry.button = Unmeasured(clear.map(button));
        entry
    }

    pub(super) fn known_as(&mut self, id: Id) {
        self.id = Unmeasured(Some(id));
    }

    /// What it is called: what the view calls it, or what a search box says it searches
    fn name(&self, beside: &Beside) -> Option<Rc<str>> {
        let says = || self.searches.then(|| Rc::from(&*self.placeholder.0));
        beside.name().or_else(says)
    }
}

impl<'a, Message: Clone + 'static> Leaf<'a, Message> for Entry<'a, Message> {
    fn view(&self, form: Level) -> Element<'a, Message> {
        self.view_beside(form, &Beside::default())
    }

    fn view_beside(&self, form: Level, beside: &Beside) -> Element<'a, Message> {
        let (held, sends) = (self.held.0, &self.sends.0);
        let mut entry = text_entry::TextEntry::new(
            held.value,
            held.secrecy,
            (held.place, held.view),
            self.placeholder.0.clone(),
            sends.on_action.clone(),
            !self.reason.0.disables(),
            self.least(),
        );
        if let Some(id) = &self.id.0 {
            entry.id = id.clone();
        }
        entry.steps = held.steps;
        entry.called = self.name(beside);
        let own = [self.reason.0.words(), self.under.0.as_deref()];
        entry.description = beside.with_the_line(own.map(|words| beside.unsaid(words)));
        entry.meaning = match beside.is_a_problem() {
            true => Some(Meaning::Failure),
            false => self.meaning.0,
        };
        entry.look = self.look.0;
        entry.accepts = self.accepts.0;
        entry.on_submit.clone_from(&sends.on_submit);
        entry.is_emptied = self.searches;
        entry.on_focus.clone_from(&sends.on_focus);
        entry.on_unfocus.clone_from(&sends.on_unfocus);
        let size = TextStyle::Interface.letter_sized();
        let icon = (self.icon.0.as_ref()).map(|icon| icon.draw(size, form));
        let button = (self.button.0.as_ref()).map(|button| button.in_a_box());
        text_menu(entry.ends(icon, button), &self.menu.0, |name| {
            cosmic::widget::icon::from_name(name).into()
        })
        .asks_history(text_entry::TextEntry::history)
        .into()
    }

    fn corners(&self) -> Option<Corners> {
        Some(look::CORNERS)
    }

    fn mistakes(&self, beside: &Beside) -> Vec<Mistake> {
        let mut mistakes = unnamed(self.name(beside).as_deref());
        mistakes.extend(self.reason.0.mistake());
        mistakes.extend(self.icon.0.as_ref().and_then(Icon::mistake));
        if let Some(button) = &self.button.0 {
            mistakes.extend(button.mistakes(&Beside::default()));
        }
        let has_no_words = self.held.0.value.is_empty() && self.placeholder.0.trim().is_empty();
        if has_no_words && self.look.0 == Look::borderless_at_rest() {
            mistakes.push(Mistake::EmptyBoxNotSeen);
        }
        mistakes
    }

    fn width(&self) -> Width {
        Width::shrinks_to(self.least()).and_grows()
    }
}

impl<Message> Entry<'_, Message> {
    fn least(&self) -> super::Measure {
        match self.searches {
            true => measures::SEARCH,
            false => measures::ENTRY,
        }
    }
}

#[cfg(test)]
#[path = "view_text_entry_tests.rs"]
mod tests;
