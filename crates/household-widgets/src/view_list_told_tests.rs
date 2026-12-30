// SPDX-License-Identifier: GPL-3.0-only

//! What a screen reader is told of a list: how many items it shows, and of each item
//! that is built which one it is.

use super::*;
use iced_accessibility::accesskit::{Node, NodeId, Role};

/// An application's view with the widgets it is kept in, and no window: what is told is
/// read from the widgets themselves.
struct Told {
    app: App,
    kept: WidgetTree,
}

impl Told {
    /// 600 trees in woods of 40, a third of them hidden, no two that are near each
    /// other of one height.
    fn new() -> Self {
        let mut app = App::new(600, 40, height);
        for (at, tree) in app.trees().enumerate() {
            tree.hidden = at % 3 == 0;
        }
        Self {
            app,
            kept: WidgetTree::empty(),
        }
    }

    /// The next view, and what it tells.
    fn view(&mut self) -> Vec<(NodeId, Node)> {
        let _window = crate::window::Context::default().enter();
        let mut view: Element<'_, Message> = self.app.view().into();
        self.kept.diff(&mut view);
        let limits = Limits::new(Size::ZERO, ROOM);
        let node = view
            .as_widget_mut()
            .layout(&mut self.kept, &renderer(), &limits);
        let unseen = mouse::Cursor::Unavailable;
        let told = view
            .as_widget()
            .a11y_nodes(Layout::new(&node), &self.kept, unseen);
        told.into()
    }

    /// Go to the tree of this number, and say what is told once it is there: the list's
    /// node, and those of its items in their order.
    fn at(&mut self, number: usize) -> ((NodeId, Node), Vec<(NodeId, Node)>) {
        let to = format!("tree-{number}");
        self.app.state.reveal(to, Reveal::Start);
        // One view goes there, and the next has all that is round it.
        for _ in 0..3 {
            self.view();
        }
        self.now()
    }

    fn now(&mut self) -> ((NodeId, Node), Vec<(NodeId, Node)>) {
        let told = self.view();
        let of = |role| told.iter().filter(move |(_, node)| node.role() == role);
        let lists: Vec<_> = of(Role::ListBox).cloned().collect();
        let [list] = lists.try_into().expect("there is one list");
        let mut items: Vec<_> = of(Role::ListItem).cloned().collect();
        items.sort_by_key(|(_, node)| node.position_in_set());
        (list, items)
    }
}

fn height(at: usize) -> (f32, f32) {
    (100.0, 20.0 + (at % 50) as f32)
}

fn place((_, node): &(NodeId, Node)) -> usize {
    node.position_in_set().expect("an item says which it is")
}

/// A shape of a list, by what it is called and what makes the trees one.
type Shape = (&'static str, fn(&mut App));

// Hidden trees are not counted and trees that are left out are, so the numbers are
// those of a list that is built whole. Which tree an item is, its height says. It is so
// in every shape a list has.
#[test]
fn a_list_tells_how_many_it_shows_and_each_item_which_it_is() {
    /// A list of items has no more than 150.
    fn of_items(app: &mut App) {
        app.windowed = false;
        app.woods.truncate(3);
    }
    let shapes: [Shape; 5] = [
        ("rows", |_| ()),
        ("items", of_items),
        ("a page with a title", |app| app.is_a_page = true),
        ("two columns", |app| {
            of_items(app);
            app.is_in_two = true;
        }),
        ("a wood hidden whole", |app| {
            app.woods[1].iter_mut().for_each(|tree| tree.hidden = true);
        }),
    ];
    for (shape, make) in shapes {
        let mut told = Told::new();
        make(&mut told.app);
        let is_whole = !told.app.windowed;
        let trees = told.app.trees().map(|tree| tree.hidden).enumerate();
        let shown = trees.filter(|(_, hidden)| !hidden);
        let shown: Vec<usize> = shown.map(|(number, _)| number).collect();
        for to in [shown[0], shown[shown.len() / 2], shown[shown.len() - 1]] {
            let what = format!("{shape}, at {to}");
            let (list, items) = told.at(to);
            assert_eq!(list.1.size_of_set(), Some(shown.len()), "{what}");
            let places: Vec<_> = items.iter().map(place).collect();
            let has = |place: &usize| shown.get(*place) == Some(&to);
            assert!(places.iter().any(has), "{what}: {places:?}");
            let follow = places.windows(2).all(|two| two[0] + 1 == two[1]);
            assert!(follow, "{what}: {places:?}");
            assert_eq!(places.len() == shown.len(), is_whole, "{what}");
            // What an item has round its tree is the same for all.
            let round = items.iter().map(|item| {
                let bounds = item.1.bounds().expect("an item says where it is");
                bounds.y1 - bounds.y0 - f64::from(height(shown[place(item)]).1)
            });
            let round: Vec<_> = round.collect();
            let is_same = round.iter().all(|more| (more - round[0]).abs() < 0.1);
            assert!(is_same, "{what}: {round:?}");
        }
    }
}

// A screen reader takes a node of another number for another thing, and loses its
// place in the list.
#[test]
fn a_list_and_its_items_are_the_same_from_view_to_view() {
    let mut told = Told::new();
    let (list, items) = told.at(301);
    let (one, was) = (items[items.len() / 2].0, place(&items[items.len() / 2]));
    let place_now = |items: &[(NodeId, Node)]| items.iter().find(|(id, _)| *id == one).map(place);
    // Some items go and others come round it.
    let (now, items) = told.at(304);
    assert_eq!((now.0, place_now(&items)), (list.0, Some(was)), "moved");
    // The first tree was hidden. It is shown now, and each after it is one further.
    told.app.woods[0][0].hidden = false;
    let (now, items) = told.now();
    let further = Some(was + 1);
    assert_eq!((now.0, place_now(&items)), (list.0, further), "one more");
}
