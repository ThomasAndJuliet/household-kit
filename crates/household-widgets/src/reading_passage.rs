// SPDX-License-Identifier: GPL-3.0-only

//! A passage of what is read, as an application has it, and how it is told of one.
//!
//! What is selected is the window's and stays there ([`super::selecting`]). An
//! application that does something with a passage, as one that lets a person comment on
//! it, asks for it on a part ([`on_passage`](crate::view::IntoPart::on_passage)) and is
//! given a [`Passage`]: names of texts, and bytes of what they say. So it means the same
//! in another window, at another width, and after the application was closed and opened.
//!
//! The part is told once the pointer is let go, and when the selection goes. It asks the
//! window at each event whether the selection has come to rest since
//! ([`Selecting::rests`](super::selecting::Selecting::rests)), which is a comparison of
//! two numbers, and only then whether the texts are its own.

use super::Key;
use super::selecting::{Around, Asked, Edge, within};
use crate::focus::{LeavesTheFocus, leaves_the_focus};
use crate::forward::InChild;
use crate::problem::{Mistake, Names};
use crate::said::Name;
use cosmic::iced::advanced::widget::{Id, Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
use cosmic::{Element, Renderer, Theme};
use std::any::Any;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

/// A place in a text that is read: which text, and where in it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    text: Name,
    at: usize,
}

impl Place {
    /// The text, by the name that its part was given
    /// ([`named`](crate::view::IntoPart::named)), or by its key where it is an item of a
    /// list.
    pub fn text(&self) -> &str {
        self.text.as_str()
    }

    pub(super) fn name(&self) -> &Name {
        &self.text
    }

    /// The byte of the text's source that it is before. It is on the boundary of a letter.
    pub fn at(&self) -> usize {
        self.at
    }
}

/// What a person selected of what is read, or an application has kept of that: from one
/// place to another, in the order of reading. There is always something in it.
///
/// Both places are in bytes of the **source** of their texts, as the application gave them,
/// and not of what is seen. A text that changes before a passage moves it, and it is the
/// application that knows how.
///
/// ```
/// use household_widgets::view::Passage;
///
/// let kept = Passage::within("verse-2", 4..9).expect("five letters");
/// assert_eq!((kept.begins().text(), kept.begins().at()), ("verse-2", 4));
/// assert_eq!(kept.ends().at(), 9);
/// assert_eq!(Passage::within("verse-2", 4..4), None);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    begins: Place,
    ends: Place,
}

impl Passage {
    /// These bytes of the text of this name, for a passage that the application has kept.
    /// None where there is nothing between the two.
    pub fn within(text: impl Into<Name>, bytes: Range<usize>) -> Option<Self> {
        let text = text.into();
        (!bytes.is_empty()).then(|| Self {
            begins: Place {
                text: text.clone(),
                at: bytes.start,
            },
            ends: Place {
                text,
                at: bytes.end,
            },
        })
    }

    /// From the beginning of what is selected in one text to the end of that in the same
    /// or a later one. None where one of them has no name
    pub(super) fn between(
        (first, from): (&Key, Range<usize>),
        (last, to): (&Key, Range<usize>),
    ) -> Option<Self> {
        let place = |key: &Key, at| {
            let text = key.name()?.clone();
            Some(Place { text, at })
        };
        Some(Self {
            begins: place(first, from.start)?,
            ends: place(last, to.end)?,
        })
    }

    /// Where it begins.
    pub fn begins(&self) -> &Place {
        &self.begins
    }

    /// Where it ends, which can be in a later text.
    pub fn ends(&self) -> &Place {
        &self.ends
    }
}

// --- Who is told ----------------------------------------------------------------

/// What a part sends for a passage in it
pub(crate) type Told<'a, Message> = Rc<dyn Fn(Option<Passage>) -> Message + 'a>;

struct Hears<'a, Message> {
    content: Element<'a, Message>,
    told: Told<'a, Message>,
}

/// `content`, which sends what `told` says of the passage that is selected in it
/// (`crate::view::IntoPart::on_passage`)
pub(crate) fn hears<'a, Message: 'a>(
    content: Element<'a, Message>,
    told: Told<'a, Message>,
) -> Element<'a, Message> {
    Element::new(Hears { content, told })
}

/// What a part was told last
struct State {
    /// How often the window's selection had come to rest by then
    rests: u64,
    has_one: bool,
}

/// Finds whether one of these texts is there
struct IsIn<'k> {
    ends: [&'k Key; 2],
    found: bool,
}

leaves_the_focus!(IsIn<'_>);
impl LeavesTheFocus for IsIn<'_> {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(asked) = state.downcast_ref::<Asked>() {
            self.found |= self.ends.contains(&&asked.key);
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Hears<'_, Message> {
    forward_widget!(Message, Theme, Renderer; children, diff, size, size_hint, layout, draw, mouse_interaction, overlay, drag_destinations, a11y_nodes);

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            rests: crate::window::reading(|it| it.rests()).unwrap_or_default(),
            has_one: false,
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let content = self.content.as_widget_mut();
        let inside = |operation: &mut dyn Operation| {
            content.operate_in(&mut tree.children, layout, renderer, operation);
        };
        within(Some(Around::Told), layout.bounds(), operation, inside);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let content = self.content.as_widget_mut();
        content.update_in(
            &mut tree.children,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        let rests = crate::window::reading(|it| it.rests());
        let Some(rests) = rests.filter(|rests| *rests != state.rests) else {
            return;
        };
        state.rests = rests;
        let ends = crate::window::reading(|it| it.ends()).flatten();
        let ends = ends.filter(|[(first, _), (last, _)]| {
            let mut is_in = IsIn {
                ends: [first, last],
                found: false,
            };
            content.operate_in(&mut tree.children, layout, renderer, &mut is_in);
            is_in.found
        });
        let passage = ends
            .and_then(|[(first, from), (last, to)]| Passage::between((&first, from), (&last, to)));
        let had_one = std::mem::replace(&mut state.has_one, passage.is_some());
        if had_one || passage.is_some() {
            shell.publish((self.told)(passage));
        }
    }
}

// --- What is wrong with the names -------------------------------------------------

/// Finds the texts that an application would not be told of rightly, for the check of a
/// view (`crate::view::View::problems`)
#[derive(Default)]
pub(crate) struct Mistaken {
    round: Vec<Around>,
    named: BTreeMap<String, usize>,
    found: Vec<(Names, Mistake)>,
}

leaves_the_focus!(Mistaken);
impl LeavesTheFocus for Mistaken {
    fn custom(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Any) {
        if let Some(edge) = state.downcast_ref::<Edge>() {
            match edge {
                Edge::Begins(around) => self.round.push(*around),
                Edge::Ends => drop(self.round.pop()),
            }
        } else if let Some(Asked { key, .. }) = state.downcast_ref::<Asked>() {
            let is_told = self.round.contains(&Around::Told);
            if !is_told || self.round.contains(&Around::Pressed) {
                return;
            }
            match key.name() {
                Some(name) => *self.named.entry(name.as_str().to_owned()).or_default() += 1,
                None => {
                    let text = Names {
                        part: String::new(),
                        holder: key.holder().to_owned(),
                        root: false,
                    };
                    self.found.push((text, Mistake::PassageInATextWithNoName));
                }
            }
        }
    }
}

impl Mistaken {
    pub(crate) fn mistakes(self) -> Vec<(Names, Mistake)> {
        let twice = self.named.into_iter().filter(|(_, texts)| *texts > 1);
        let twice = twice.map(|(part, texts)| {
            let text = Names {
                part,
                holder: String::new(),
                root: false,
            };
            (text, Mistake::PassageInTextsOfOneName { texts })
        });
        self.found.into_iter().chain(twice).collect()
    }
}
