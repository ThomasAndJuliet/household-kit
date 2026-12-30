// SPDX-License-Identifier: GPL-3.0-only

//! State kept by a name: how a named part of a view keeps what is in it where
//! another stage builds it at another place, and where its neighbours come and go.
//!
//! The toolkit keeps a widget's state by its place in the tree of widgets. That is
//! wrong for a part that a view names:
//!
//! - **It stands at another place in another stage.** A view's stages are different
//!   trees, and so are those of an own root in it. By place alone a scroller would
//!   start again at its top whenever the stage changes, and a text box would lose the
//!   focus and the caret under the hands of a person who types.
//! - **Its neighbours come and go.** A filter hides a row, a provider is added, and by
//!   place alone the row after one that went would be given that one's state: the text
//!   being typed in one setting would land in the next.
//!
//! So each named part is wrapped in the one widget of this module (`KeepsState`), which
//! keeps what is inside it under a key and is given it back wherever it is built under
//! that key. Among what one holder shows it is matched by the key too (`Placing::diff`
//! matches a widget that has a name id by it). What the part is made of has no say: the
//! keeper goes round the outermost thing held for it (`Child::held`, step 8). A part
//! that moves to another holder has another name path there and starts afresh, unless it
//! is an item of a list (`crate::view::list`): that one is known by its list and its
//! key, and keeps its state in whichever column, group and stage it stands.
//!
//! **A strip and what is in it.** A scroller or an own root and the one part it shows
//! are known by one name (`Child::known_at`), and each has something to keep: how far
//! the strip is scrolled, and the text in the box. The part has the key itself, so that
//! it is the same one in a stage with no strip; what is round it has that key and
//! `:round` (`Keys::kept_under`).
//!
//! The key is made where the part is rendered (`Keys::kept_under`).
//! For a part in no list it is the view's key, which says which view
//! this is among the views of its window (`root::Root`), then `/`, then
//! the part's name path from the stage's root. So the same part in
//! another stage has the same key, and the same view shown twice has
//! two. Two parts of one view that are given the same name path would
//! be given one state between them; a view's names are told apart by
//! their holders' names, so that is two siblings of one name, which is
//! a mistake in the view.
use super::*;
use crate::forward::InChild;

/// A view whose state is kept by a name and not by its place in the tree of widgets
/// (the module's documentation).
///
/// iced keeps a widget's state by its place. The pinned fork also keeps
/// the state of a widget whose id is a name: every such widget's state and
/// children are taken out of the kept tree (`Tree::take_all_named`), for a
/// view by its root before it matches what it shows with that tree
/// (`root::Root`), and `Tree::diff` gives them to the widget of that name
/// wherever it is built. iced's own `Scrollable` is not such a
/// widget (its id is a pair of ids, which the fork does not take), so this
/// wrapper is: its children, which it is given back, are the scrollable's
/// tree with the offset in it.
///
/// The fork does this fully in one case only: where the widget is built in
/// a place that had no widget, or that held this same wrapper. Where the
/// place held another widget, it goes wrong in two ways, and this wrapper
/// is made so that neither happens. Both use the fork's own store, and
/// nothing is kept beside it.
///
/// - Where the place held a widget of the same tag, `Tree::diff` takes the
///   named state out of the store, puts the kept children back only into
///   children the reused tree already has, and drops the rest: reusing a
///   leaf's tree, which has none, loses the scrollable's. So this wrapper
///   has a tag of its own (`tag`, `state`), which no other widget's place
///   matches.
/// - Where the place held a widget of another tag, which is then every
///   other widget, `Tree::diff` makes a new tree and does not look the
///   name up. `diff` here looks it up.
///
/// **When this can go.** It completes two cases of `Tree::diff` in the
/// pinned fork (libcosmic `cb889ef`, `iced/core/src/widget/tree.rs`): the
/// tags match and the kept children are put back only into children the
/// reused tree already has (lines 223 to 249), and the tags differ and a
/// new tree is made with no look at the store of named states (line 264,
/// after `tag_match` at line 167). When the fork gives a named widget its
/// kept state and children whole in both cases, this wrapper does nothing
/// the fork does not, and a named scroller can be the scrollable itself.
pub(super) struct KeepsState<'a, Message> {
    content: Element<'a, Message>,
    name: String,
    id: widget::Id,
}

/// The state of a `KeepsState`: nothing, of a type of its own, so that its
/// tag is its own.
struct KeptByName;

/// The state of the child of a `KeepsState` until it is made (`KeepsState::make`).
///
/// `Tree::diff` asks a named widget for its `children` each time that it gives it back
/// what was kept, and drops the answer. Were that the whole of what is inside, each part
/// of a view would be made anew once for every named part round it, on every view.
struct NotMade;

impl<'a, Message> KeepsState<'a, Message> {
    /// `content`, with its state kept under `key`. The key is the whole of
    /// what tells this state from every other kept in the window, and the
    /// caller makes it (`Keys::kept_under`): nothing here adds to it.
    pub(super) fn new(content: Element<'a, Message>, key: String) -> Self {
        Self {
            content,
            id: widget::Id::new(key.clone()),
            name: key,
        }
    }

    /// The child in `tree` made, where it is not yet (`NotMade`): as the tree is
    /// reconciled, and as a new one is laid out without that. Nothing reads a tree before
    /// the one or the other.
    fn make(&self, tree: &mut Tree) {
        for child in &mut tree.children {
            if matches!(&child.state, tree::State::Some(state) if state.is::<NotMade>()) {
                *child = Tree::new(&self.content);
            }
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for KeepsState<'_, Message> {
    forward_widget!(Message, Theme, Renderer; size, draw, update, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<KeptByName>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(KeptByName)
    }
    /// One child that is only marked as what it will be (`NotMade`): what was kept is put
    /// in its place where the two are the same widget (`Tree::diff`).
    fn children(&self) -> Vec<Tree> {
        let content = self.content.as_widget();
        vec![Tree {
            id: content.id(),
            tag: content.tag(),
            state: tree::State::new(NotMade),
            children: Vec::new(),
        }]
    }
    fn diff(&mut self, tree: &mut Tree) {
        // Where the store cannot be had, nothing is taken, and what is
        // inside starts from the state at its place (`with_named_states`).
        let kept = with_named_states(|named| named.remove(self.name.as_str())).flatten();
        if let Some((_, _, children)) = kept {
            // What it keeps is its one child's tree. Neither its own tag
            // nor the child's is compared here: the line below does that,
            // and makes a new tree for a child that is no longer the same
            // widget (`Tree::diff`), whatever was kept under the name.
            for (at, child) in children {
                if let Some(mine) = tree.children.get_mut(at) {
                    *mine = child;
                }
            }
        }
        self.make(tree);
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.make(tree);
        let content = self.content.as_widget_mut();
        InChild::layout_in(content, &mut tree.children, renderer, limits)
    }
    fn id(&self) -> Option<widget::Id> {
        Some(self.id.clone())
    }
    fn set_id(&mut self, id: widget::Id) {
        self.id = id;
    }
}
