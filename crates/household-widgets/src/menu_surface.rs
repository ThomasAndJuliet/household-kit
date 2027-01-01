// SPDX-License-Identifier: GPL-3.0-only
//! Adapter from resolved menu metadata to compositional native popup contents.
//! The popup host itself continues to accept arbitrary widget compositions.

use crate::layout::{
    self, Alignment, AnchorCandidate, Attachment, Level, Presentation, PresentationFamily,
    PresentationRequest, Side, Stage,
};
use crate::menu::{FindIcon, Menu, MenuMark, Row, RowTone};
use crate::menu_parts::{self, ActionRow, RowContour, RowSlots};
#[cfg(test)]
use crate::popup::Anchors;
use crate::popup::{FocusTarget, Panel};
use crate::pressable::Standing;
use crate::scroll::Follows;
use crate::spacing::{Kind, SPACE_XXS};
use crate::window::{Owner, SourceRegion};
use cosmic::iced::advanced::widget::Id;
use cosmic::iced::widget::scrollable::{Direction, Scrollbar};
use cosmic::iced::{Length, Rectangle, Size};
use cosmic::{Element, widget};
use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// How long the pointer rests on a submenu's row before its submenu opens
/// beside the menu, as desktop menus do (GTK's default menu popup delay):
/// long enough that crossing rows on the way to an open submenu does not
/// switch it.
pub const SUBMENU_DELAY: std::time::Duration = std::time::Duration::from_millis(225);

/// A stable key within a menu: inserting a differently named row does not move
/// an open submenu to a different item. Repeated labels use occurrence order.
pub fn row_key(label: &str, folder: bool, occurrence: usize) -> usize {
    let mut hash = DefaultHasher::new();
    (label, folder, occurrence).hash(&mut hash);
    hash.finish() as usize
}

/// The first word of `text`, up to eight characters: the readable run that
/// the minimum width probe measures.
fn first_run(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or(text)
        .chars()
        .take(8)
        .collect()
}

pub fn row_id(namespace: &str, path: &[usize], key: usize) -> Id {
    Id::new(format!("{namespace}:menu:{path:?}:{key}"))
}

/// The key of a [`Row::More`] within its menu. A More is told apart from an
/// item or a folder of the same label by its kind, from another More of its
/// label by occurrence order, and from the Mores of a More's own rows by
/// `parent`, the key of the More that reveals them.
pub fn more_key(parent: Option<usize>, label: &str, occurrence: usize) -> usize {
    let mut hash = DefaultHasher::new();
    ("more", parent, label, occurrence).hash(&mut hash);
    hash.finish() as usize
}

/// The disclosure key the window chain stores for the More row `key` of the
/// menu at `path`: the chain's expansion set is one flat set for the whole
/// session, so the key names the menu (its path of submenu keys, which
/// includes the keys of inline submenus) as well as the row. Two Mores of the
/// same label in different submenus, or in a submenu and its parent, never
/// share a state. Ask the chain with
/// [`ChainRequest::is_expanded`](crate::window::ChainRequest::is_expanded).
pub fn expansion_key(path: &[usize], more: usize) -> usize {
    let mut hash = DefaultHasher::new();
    ("disclosure", path, more).hash(&mut hash);
    hash.finish() as usize
}

/// One level of a menu as drawn: its rows with the expanded disclosures
/// replaced by the rows they reveal, and each row's key.
struct Shown<'m, M: Clone> {
    menu: std::borrow::Cow<'m, Menu<M>>,
    keys: Vec<usize>,
}

/// Which disclosures a drawing of a level shows expanded
#[derive(Clone, Copy, PartialEq)]
enum Reveal {
    /// The session's: the chain's disclosure state
    State,
    /// All of them: what the width probe measures, so the card is as wide as
    /// its widest revealed row before anything is expanded
    All,
    /// None: the collapsed card, which the width probe also measures
    None,
}

/// The rows of `menu` that a drawing shows, with their keys. A row's key is
/// its [`row_key`] among the shown rows; a More keeps the [`more_key`] it has
/// among the rows that declare it, so that revealing a sibling never changes
/// which disclosure a row names.
fn level<'m, M: Clone>(
    menu: &'m Menu<M>,
    path: &[usize],
    expanded: &dyn Fn(usize) -> bool,
    all: bool,
) -> Shown<'m, M> {
    fn walk<M: Clone>(
        rows: &[Row<M>],
        parent: Option<usize>,
        path: &[usize],
        expanded: &dyn Fn(usize) -> bool,
        all: bool,
        out: &mut Vec<(Row<M>, Option<usize>)>,
    ) {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for row in rows {
            let Row::More(label, rest) = row else {
                out.push((row.clone(), None));
                continue;
            };
            let occurrence = counts.entry(label.as_str()).or_insert(0);
            let key = more_key(parent, label, *occurrence);
            *occurrence += 1;
            if all || expanded(expansion_key(path, key)) {
                walk(rest.rows(), Some(key), path, expanded, all, out);
            } else {
                out.push((row.clone(), Some(key)));
            }
        }
    }
    if !menu.rows().iter().any(|row| matches!(row, Row::More(_, _))) {
        return Shown {
            keys: keys(menu.rows(), &vec![None; menu.rows().len()]),
            menu: std::borrow::Cow::Borrowed(menu),
        };
    }
    let mut shown = Vec::new();
    walk(menu.rows(), None, path, expanded, all, &mut shown);
    let more: Vec<_> = shown.iter().map(|(_, key)| *key).collect();
    let rows: Vec<_> = shown.into_iter().map(|(row, _)| row).collect();
    let keys = keys(&rows, &more);
    let menu = rows.into_iter().fold(Menu::new(), Menu::push);
    Shown {
        menu: std::borrow::Cow::Owned(menu),
        keys,
    }
}

/// The keys of `rows`; `more` gives the key already fixed for a More row.
fn keys<M>(rows: &[Row<M>], more: &[Option<usize>]) -> Vec<usize> {
    let mut counts = HashMap::new();
    rows.iter()
        .zip(more)
        .map(|(row, fixed)| {
            let (label, folder) = match row {
                Row::Item(item) => (item.label.as_str(), false),
                Row::Folder(label, _) => (label.as_str(), true),
                Row::More(label, _) => (label.as_str(), false),
                Row::Divider => ("", false),
            };
            if let Some(key) = fixed {
                return *key;
            }
            let occurrence = counts.entry((label, folder)).or_insert(0);
            let key = row_key(label, folder, *occurrence);
            *occurrence += 1;
            key
        })
        .collect()
}

/// The session's disclosure state, as the window chain holds it
struct Disclosure<M> {
    expanded: std::collections::BTreeSet<usize>,
    on_expand: Rc<dyn Fn(usize, bool) -> M>,
}

impl<M> Clone for Disclosure<M> {
    fn clone(&self) -> Self {
        Self {
            expanded: self.expanded.clone(),
            on_expand: self.on_expand.clone(),
        }
    }
}

pub(crate) struct MenuSurface<M> {
    menu: Menu<M>,
    find_icon: FindIcon,
    owner: Owner,
    namespace: String,
    candidates: Vec<AnchorCandidate>,
    /// Exclusive choices are shown by their whole row and have no radio
    /// glyph ([`Self::choice_rows`])
    whole_row_choices: bool,
    row_gap: f32,
    preferred_width: Option<Preferred>,
    root_region: Option<SourceRegion>,
    initial_target: Option<usize>,
    hover: Option<Hover<M>>,
    disclosure: Option<Disclosure<M>>,
}

/// Opening submenus beside their menu by the pointer's resting on a row
struct Hover<M> {
    on_path: Rc<dyn Fn(Vec<usize>) -> M>,
    /// The panel index of the open level the pointer's resting opened
    level: Option<usize>,
}

impl<M> Clone for Hover<M> {
    fn clone(&self) -> Self {
        Self {
            on_path: self.on_path.clone(),
            level: self.level,
        }
    }
}

impl<M: Clone + 'static> MenuSurface<M> {
    /// The cards of `menu`, whose rows are sources of the registry `owner`
    /// names: the window's, or for the host tests an explicit one
    pub(crate) fn new(
        menu: Menu<M>,
        find_icon: FindIcon,
        owner: impl Into<Owner>,
        namespace: String,
    ) -> Self {
        let owner = owner.into();
        Self {
            menu,
            find_icon,
            owner,
            namespace,
            candidates: below_or_above(),
            whole_row_choices: false,
            row_gap: RowSlots::default().gap,
            preferred_width: None,
            root_region: None,
            initial_target: None,
            hover: None,
            disclosure: None,
        }
    }

    /// The session's disclosure state for the menu's [`Row::More`] rows:
    /// `expanded` is the set of expansion keys ([`expansion_key`]) the window
    /// chain holds and `on_expand` makes the message that expands or
    /// collapses one.
    ///
    /// How a More flows through the window: the row is drawn as a Tertiary
    /// action; activating it publishes `on_expand(expansion_key(path, key),
    /// true)`, which is not an action of the menu, so the chain stays open; the
    /// window stores the key in the chain's session state and rebuilds the
    /// panels with it in `expanded`; the menu then shows the hidden rows where
    /// the More was. The focused row's identity is gone with the More row, and
    /// the host keeps the keyboard's position in the list, which is now the
    /// first revealed row. Without this call a menu shows every disclosure
    /// expanded, since nothing could ever expand it.
    pub fn disclosures(
        mut self,
        expanded: std::collections::BTreeSet<usize>,
        on_expand: impl Fn(usize, bool) -> M + 'static,
    ) -> Self {
        self.disclosure = Some(Disclosure {
            expanded,
            on_expand: Rc::new(on_expand),
        });
        self
    }

    /// The root panel's keyboard target on opening is its row `index` (a
    /// dropdown's selected option) rather than the first.
    pub fn initial_target(mut self, index: Option<usize>) -> Self {
        self.initial_target = index;
        self
    }

    /// Anchor the root panel at `region` of its source: a context menu at the
    /// pointer, or at the focused control when a key opened it.
    pub fn root_region(mut self, region: Option<SourceRegion>) -> Self {
        self.root_region = region;
        self
    }

    /// Submenus open beside their menu when the pointer rests on their row for
    /// [`SUBMENU_DELAY`], with `on_path`; resting on another row of that menu
    /// closes them again. Never in a menu that shows a submenu inline: an
    /// inline expansion opens and closes only explicitly (12 Nov 2026). `level`
    /// is the panel index of the level this opened, if the open path's last is
    /// one: it is shown beside its parent or not at all, and a click on its row
    /// keeps it open.
    pub fn hover(
        mut self,
        on_path: impl Fn(Vec<usize>) -> M + 'static,
        level: Option<usize>,
    ) -> Self {
        self.hover = Some(Hover {
            on_path: Rc::new(on_path),
            level,
        });
        self
    }

    /// Show exclusive choices through their whole-row appearance (the chosen
    /// row in a grey fill, its label emphasised) instead of radio glyphs.
    /// Checkbox marks remain available.
    pub fn choice_rows(mut self) -> Self {
        self.whole_row_choices = true;
        self
    }

    /// A dropdown's list: [`Self::choice_rows`], with the same themed icon
    /// gap as the trigger, in a card that prefers what its rows need to
    /// show their words whole, and the width of its source, the trigger,
    /// where that is more. So the list is as wide as its trigger, and never
    /// so narrow that an option wraps. That needs room in the window for the
    /// list's shadow too, which reaches 8 px beyond the trigger's end: where
    /// there is less, the list is narrower by what is wanting. The
    /// trigger's width is that of its whole box in the window, asked each
    /// time the card is laid out, so the list follows a trigger that changes
    /// while it is open. What a row needs is measured through the rows
    /// themselves, as they are drawn: each label in its style (the chosen
    /// one emphasised), the icon column every row has when any row has an
    /// icon, the row that reveals the rest. The trigger cannot say it: it
    /// measures each option alone, in the one style of the closed dropdown.
    pub fn dropdown_rows(self) -> Self {
        let mut surface = self.choice_rows();
        surface.row_gap = crate::dropdown::icon_gap();
        surface.preferred_width = Some(Preferred::AtLeastSource);
        surface
    }

    /// The card is exactly `width` wide, whatever its rows need: for a menu
    /// whose width an application decides (a menu of a width family, which
    /// is as wide as its fellows; a right-click menu kept at the width it
    /// had). Rows that need more wrap. While the card fits its window the
    /// rows take the whole inside of that width, in a menu with a
    /// [`Row::More`] as in any other; where it scrolls, the scrollbar's
    /// column comes out of the rows. Inline descendants inherit their
    /// parent's allocation rather than negotiating a second width; separate
    /// submenu cards retain this policy. A dropdown's list does not use
    /// it: [`Self::dropdown_rows`] is no narrower than its trigger.
    pub fn preferred_width(mut self, width: f32) -> Self {
        self.preferred_width = Some(Preferred::Exactly(width));
        self
    }

    pub fn root_candidates(mut self, candidates: Vec<AnchorCandidate>) -> Self {
        self.candidates = candidates;
        self
    }

    /// `path` contains opaque row keys, not positions in a changing list.
    pub fn panels<'a>(
        self,
        source: Id,
        path: Vec<usize>,
        on_path: impl Fn(Vec<usize>) -> M + 'static,
        on_action: impl Fn(M) -> M + 'static,
    ) -> Vec<Panel<'a, M>> {
        let mut content = Content {
            menu: self.menu,
            find_icon: self.find_icon,
            owner: self.owner,
            namespace: self.namespace,
            path: Vec::new(),
            open: path.clone(),
            on_path: Rc::new(on_path),
            on_action: Rc::new(on_action),
            whole_row_choices: self.whole_row_choices,
            row_gap: self.row_gap,
            source: source.clone(),
            preferred_width: self.preferred_width,
            hover: self.hover.clone(),
            disclosure: self.disclosure.clone(),
            reveal: Reveal::State,
        };
        let mut definitions = vec![(content.clone(), source, self.candidates)];
        let mut stale = None;
        for key in path {
            let submenu = {
                let level = content.level();
                level
                    .menu
                    .rows()
                    .iter()
                    .zip(level.keys.iter())
                    .find_map(|(row, candidate)| {
                        if key != *candidate {
                            return None;
                        }
                        if let Row::Folder(_, submenu) = row {
                            Some(submenu.clone())
                        } else {
                            None
                        }
                    })
            };
            let source = row_id(&content.namespace, &content.path, key);
            content.path.push(key);
            let Some(submenu) = submenu else {
                // Preserve a missing source in the requested chain so the host
                // reports NoFit and the application closes the stale session.
                stale = Some(
                    Panel::new(Attachment::beside(Rectangle::default()), Vec::new()).source(source),
                );
                break;
            };
            content.menu = submenu;
            let candidates = [Side::Right, Side::Left]
                .into_iter()
                .map(|side| AnchorCandidate::new(side, Alignment::StartBounded))
                .collect();
            definitions.push((content.clone(), source, candidates));
        }
        let count = definitions.len();
        let mut panels: Vec<_> = definitions
            .into_iter()
            .enumerate()
            .map(|(index, (content, source, candidates))| {
                let mut panel = content.panel(source, candidates).embedded_compositions(
                    (1..count - index)
                        .map(|embedded| content.stages(embedded))
                        .collect(),
                );
                if index > 0 {
                    panel = panel.beside_previous_surface();
                }
                panel
            })
            .collect();
        if let Some(stale) = stale {
            panels.push(stale);
        }
        if let Some(index) = self.initial_target
            && !panels.is_empty()
        {
            let root = panels.remove(0).focus_initial(index);
            panels.insert(0, root);
        }
        if let Some(region) = self.root_region
            && !panels.is_empty()
        {
            let root = panels.remove(0).source_region(region);
            panels.insert(0, root);
        }
        if let Some(level) = self.hover.as_ref().and_then(|hover| hover.level)
            && level > 0
            && level < panels.len()
        {
            let opened = panels.remove(level).lateral_only();
            panels.insert(level, opened);
        }
        panels
    }
}

#[derive(Clone)]
struct Content<M> {
    menu: Menu<M>,
    find_icon: FindIcon,
    owner: Owner,
    namespace: String,
    path: Vec<usize>,
    open: Vec<usize>,
    on_path: Rc<dyn Fn(Vec<usize>) -> M>,
    on_action: Rc<dyn Fn(M) -> M>,
    whole_row_choices: bool,
    row_gap: f32,
    /// What the whole menu is opened from: the root card's source
    source: Id,
    preferred_width: Option<Preferred>,
    hover: Option<Hover<M>>,
    disclosure: Option<Disclosure<M>>,
    reveal: Reveal,
}

impl<M: Clone + 'static> Content<M> {
    /// This menu's rows as drawn now, with their keys
    fn level(&self) -> Shown<'_, M> {
        let expanded = |key: usize| {
            self.disclosure
                .as_ref()
                .is_none_or(|disclosure| disclosure.expanded.contains(&key))
        };
        match self.reveal {
            Reveal::State => level(&self.menu, &self.path, &expanded, false),
            Reveal::All => level(&self.menu, &self.path, &expanded, true),
            Reveal::None => level(&self.menu, &self.path, &|_| false, false),
        }
    }
    /// The messages of a More row `key` of this menu: expand it
    fn expand(&self, key: usize) -> Option<M> {
        let disclosure = self.disclosure.as_ref()?;
        Some((disclosure.on_expand)(expansion_key(&self.path, key), true))
    }

    /// What activating submenu row `path`, open or not, does: open it, or
    /// close it; but one the pointer's resting opened stays open, as the
    /// click that usually follows the resting means to open it
    fn folder_toggle(&self, path: &[usize]) -> M {
        let open = self.open.starts_with(path);
        let rested = self
            .hover
            .as_ref()
            .is_some_and(|hover| hover.level == Some(path.len()) && self.open.len() == path.len());
        if open && !rested {
            (self.on_path)(self.path.clone())
        } else {
            (self.on_path)(path.to_vec())
        }
    }
    #[cfg_attr(
        not(test),
        expect(
            clippy::indexing_slicing,
            reason = "the menus' rebuild as attached surfaces"
        )
    )]
    fn panel<'a>(&self, source: Id, candidates: Vec<AnchorCandidate>) -> Panel<'a, M> {
        let level = self.level();
        let keys = &level.keys;
        let targets = crate::menu::ordered(level.menu.rows())
            .into_iter()
            .flatten()
            .filter_map(|at| {
                let target = FocusTarget::new(row_id(&self.namespace, &self.path, keys[at]));
                match &level.menu.rows()[at] {
                    Row::Item(_) | Row::More(_, _) => Some(target),
                    Row::Folder(_, _) => {
                        let mut path = self.path.clone();
                        path.push(keys[at]);
                        Some(target.open((self.on_path)(path)))
                    }
                    Row::Divider => None,
                }
            })
            .collect();
        let mut hash = DefaultHasher::new();
        (&self.namespace, &self.path).hash(&mut hash);
        Panel::new(
            Attachment::new(Rectangle::default(), candidates),
            self.stages(0),
        )
        .source(source)
        .surface_insets(crate::popup_surface::shadow_padding())
        .key(hash.finish())
        .focus_targets(targets)
        .focus_first()
    }

    /// Whether the folder row `key` of this menu is the one that is open
    fn is_open(&self, key: usize) -> bool {
        self.open.get(self.path.len()) == Some(&key)
    }

    /// The content of `submenu`, the folder row `key` of this menu, for a
    /// card that draws it inside itself
    fn inside(&self, key: usize, submenu: &Menu<M>) -> Self {
        let mut child = self.clone();
        child.menu = submenu.clone();
        child.path.push(key);
        child
    }

    /// Whether this card can reveal rows, and so grow taller by a press on
    /// a "show the rest" row, with `embedded` of its open submenus drawn
    /// inside it: it has a [`Row::More`] of its own, shown or already
    /// expanded, or a submenu that is drawn inside it can. A submenu that
    /// opens beside it has a card of its own, and what that one reveals
    /// changes nothing of this one. On a surface that was given no
    /// disclosures ([`MenuSurface::disclosures`]) there is no such row to
    /// press, in this card or in one of its submenus: every hidden row shows
    /// from the start.
    fn can_reveal(&self, embedded: usize) -> bool {
        if self.disclosure.is_none() {
            return false;
        }
        let is_more = |row: &Row<M>| matches!(row, Row::More(_, _));
        if self.menu.rows().iter().any(is_more) {
            return true;
        }
        let level = self.level();
        embedded > 0
            && (level.menu.rows().iter().zip(&level.keys)).any(|(row, key)| match row {
                Row::Folder(_, submenu) if self.is_open(*key) => {
                    self.inside(*key, submenu).can_reveal(embedded - 1)
                }
                _ => false,
            })
    }

    /// The width probes' contents: a card that can reveal rows
    /// ([`Self::can_reveal`]) is measured fully revealed and fully collapsed
    /// (the More row's own label counts), so its rows need the same width
    /// before and after any expansion (rule 8b; [`Self::counted_column`] is
    /// the other half, for the card)
    fn probe_variants(&self, can_reveal: bool) -> Vec<Self> {
        if !can_reveal {
            return vec![self.clone()];
        }
        [Reveal::All, Reveal::None]
            .into_iter()
            .map(|reveal| Self {
                reveal,
                ..self.clone()
            })
            .collect()
    }

    /// The widest of the probes' `minimum` or preferred widths
    fn probed_width(
        variants: &[Self],
        embedded: usize,
        minimum: bool,
        level: Level,
        renderer: &cosmic::Renderer,
    ) -> f32 {
        variants
            .iter()
            .map(|content| {
                content
                    .probe(embedded, minimum)
                    .query(level, renderer)
                    .preferred
                    .width
            })
            .fold(0.0, f32::max)
    }

    /// What the card is no narrower than, whatever its rows need: the box
    /// of the menu's source as the window has it now, where the card is to
    /// be as wide ([`Preferred::AtLeastSource`]), and nothing otherwise
    fn least_width(&self) -> f32 {
        match self.preferred_width {
            Some(Preferred::AtLeastSource) => self
                .owner
                .resolve()
                .and_then(|anchors| anchors.source_width(&self.source))
                .unwrap_or(0.0),
            Some(Preferred::Exactly(_)) | None => 0.0,
        }
    }

    /// The scrollbar's column, as the card that fits counts it in its
    /// width. Revealing rows can make a card scroll, and the card must then
    /// be as wide as it was (rule 8b), so a card that can reveal rows
    /// ([`Self::can_reveal`]) is wide enough for a scrollbar from the
    /// start; one of an exact width is as wide as it was said to be. It is
    /// room and not an empty strip: while the card fits, its rows take the
    /// whole inside of it, and a row's wash and a divider end as far from
    /// the right edge as from the left. When it scrolls the rows give the
    /// column to the scrollbar; they start where they did, and only what
    /// stands at their right end moves.
    ///
    /// Any other card counts no column, and is wider by one only where it
    /// scrolls. A press on a folder that opens inside the card can make it
    /// scroll too, and is not provided for here: it puts the submenu's rows
    /// in the card, so the card is measured anew and its width can change
    /// with or without a scrollbar.
    fn counted_column(can_reveal: bool) -> f32 {
        if can_reveal { SCROLLBAR } else { 0.0 }
    }

    #[cfg_attr(
        not(test),
        expect(
            clippy::expect_used,
            reason = "a presentation valid by its type, in the layout's interface"
        )
    )]
    fn stages<'a>(&self, embedded: usize) -> Vec<Stage<'a, M>> {
        let normal = self.clone();
        let can_reveal = self.can_reveal(embedded);
        let counted_column = Self::counted_column(can_reveal);
        let scrolling = self.clone();
        let (card, scrolling_card) = (self.clone(), self.clone());
        let variants = Rc::new(self.probe_variants(can_reveal));
        let scroll_minimum = variants.clone();
        let scroll_variants = variants.clone();
        vec![
            Stage::new(
                Level::Preferred,
                menu_family()
                    .prepare(
                        Presentation::default().into(),
                        PresentationRequest::default(),
                        move |_| {
                            let child = layout::child(move |_| normal.view(false, embedded));
                            let child = measured(child, card, variants, embedded, counted_column);
                            crate::popup_surface::reserve_shadow(child)
                        },
                    )
                    .expect("validated menu presentation"),
            ),
            Stage::new(
                Level::Mild,
                menu_family()
                    .prepare(
                        Presentation::default().into(),
                        PresentationRequest::default(),
                        move |_| {
                            let child = layout::scroll_child_with_minimum(
                                move |_| scrolling.view(true, embedded),
                                move |level, renderer| {
                                    Size::new(
                                        SCROLLBAR
                                            + Self::probed_width(
                                                &scroll_minimum,
                                                embedded,
                                                true,
                                                level,
                                                renderer,
                                            ),
                                        72.0,
                                    )
                                },
                            );
                            let child = measured(
                                child,
                                scrolling_card,
                                scroll_variants,
                                embedded,
                                SCROLLBAR,
                            );
                            crate::popup_surface::reserve_shadow(child).grow_height(1.0)
                        },
                    )
                    .expect("validated menu presentation"),
            ),
        ]
    }

    /// A readable label run (first word, up to eight characters), measured
    /// through the real rows, in their styles, with every actual gutter and trailing
    /// control, defines this family's useful width. Full labels are never
    /// shortened in the selected composition; native text wraps at that width.
    fn probe(&self, embedded: usize, minimum: bool) -> layout::Child<'static, M> {
        let content = self.clone();
        layout::child(move |_| {
            widget::container(content.rows_view(embedded, Some(minimum), false))
                .padding(Kind::Popup.inset())
                .into()
        })
    }

    fn view(&self, scrolling: bool, embedded: usize) -> Element<'static, M> {
        let body = self.rows_view(embedded, None, false);
        let inner: Element<'static, M> = if scrolling {
            // The scrollbar takes its own column beside the rows: laid over
            // them it covered the inline frame's right border
            let scroll: Element<'static, M> = widget::scrollable(body)
                .direction(Direction::Vertical(
                    Scrollbar::new()
                        .width(SCROLLBAR)
                        .scroller_width(SCROLLBAR)
                        .spacing(0),
                ))
                .id(Id::new(format!(
                    "{}:menu-scroll:{:?}",
                    self.namespace, self.path
                )))
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
            let scroll: Element<'static, M> = Follows::new(scroll).into();
            crate::popup::state_scope(
                Id::new(format!(
                    "{}:menu-scroll-state:{:?}",
                    self.namespace, self.path
                )),
                scroll,
            )
        } else {
            body
        };
        let card = widget::container(inner)
            .padding(Kind::Popup.inset())
            .width(Length::Fill)
            .class(crate::popup_surface::style());
        if scrolling {
            card.height(Length::Fill).into()
        } else {
            card.into()
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            clippy::expect_used,
            reason = "a presentation valid by its type, in the layout's interface"
        )
    )]
    #[cfg_attr(
        not(test),
        expect(
            clippy::indexing_slicing,
            reason = "the menus' rebuild as attached surfaces"
        )
    )]
    fn rows_view(&self, embedded: usize, probe: Option<bool>, framed: bool) -> Element<'static, M> {
        let shown = self.level();
        let rows = shown.menu.rows();
        let keys = &shown.keys;
        // The columns are reserved for every row the menu can reveal, so
        // expanding a disclosure moves no label sideways
        let all = Self {
            reveal: Reveal::All,
            ..self.clone()
        };
        let all = all.level();
        let slot_rows = all.menu.rows();
        let frame_inset = menu_parts::frame_inset();
        // A menu row's padding. The title of an inline frame stands on the
        // frame's own edge, so it takes the frame's inset (its thickest
        // border, drawn inside the edge) in its padding; the rows under it
        // get that inset from the frame, and their labels line up
        let row_padding = |inline: bool| {
            let mut padding = Kind::MenuRow.inset();
            if inline {
                padding.left += frame_inset;
                padding.right += frame_inset;
            }
            padding
        };
        // The frame an open folder draws inside the menu stands one `SPACE_XXS`
        // from the menu's rows: the menu's own detail, not a kind
        let nested_inset = SPACE_XXS;
        let slots = RowSlots {
            mark_width: slot_rows
                .iter()
                .any(|row| matches!(row, Row::Item(item) if item.mark.is_some() && !(self.whole_row_choices && matches!(item.mark, Some(MenuMark::Radio(_))))))
                .then_some(f32::from(crate::menu::LABEL.letter_sized())),
            icon_width: slot_rows
                .iter()
                .any(|row| matches!(row, Row::Item(item) if item.icon.is_some()))
                .then_some(f32::from(crate::menu::LABEL.letter_sized())),
            gap: self.row_gap,
        };
        // The rows between two dividers are a group: `filling` is the one
        // being filled, and a divider closes it into `groups`
        let mut groups = Vec::new();
        let mut filling = Vec::new();
        let ordered = crate::menu::ordered(rows);
        let last = ordered.iter().rev().flatten().next().copied();
        for at in ordered {
            let Some(at) = at else {
                groups.push(std::mem::take(&mut filling));
                continue;
            };
            let id = row_id(&self.namespace, &self.path, keys[at]);
            let branch_open = matches!(rows[at], Row::Folder(_, _)) && self.is_open(keys[at]);
            let inline = embedded > 0 && branch_open;
            let contour = if inline {
                RowContour::OpenTitle
            } else if framed && last == Some(at) {
                RowContour::FrameBottom { inset: frame_inset }
            } else {
                RowContour::Rounded
            };
            let selected = matches!(&rows[at], Row::Item(item) if item.is_chosen());
            let (mark, icon, label, trailing, message, reason, tone, detail, tertiary) =
                match &rows[at] {
                    Row::Divider => {
                        groups.push(std::mem::take(&mut filling));
                        continue;
                    }
                    Row::Item(item) => {
                        let colours = crate::menu::row_colours(item.tone());
                        let mark = match item.mark {
                            Some(MenuMark::Check(true)) => Some("object-select-symbolic"),
                            Some(MenuMark::Radio(true)) if !self.whole_row_choices => {
                                Some("radio-chosen-symbolic")
                            }
                            Some(MenuMark::Radio(false)) if !self.whole_row_choices => {
                                Some("radio-empty-symbolic")
                            }
                            _ => None,
                        }
                        .map(|name| {
                            widget::icon::icon((self.find_icon)(name))
                                .size(crate::menu::LABEL.letter_sized())
                                .class(colours.icon.clone())
                                .into()
                        });
                        let icon = item.icon.clone().map(|icon| {
                            let class = colours.of_icon(&icon);
                            widget::icon::icon(icon)
                                .size(crate::menu::LABEL.letter_sized())
                                .class(class)
                                .into()
                        });
                        let trailing = item.shortcut.as_ref().map(|key| {
                            crate::menu::LABEL
                                .text(key.to_string())
                                .class(colours.shortcut)
                                .into()
                        });
                        (
                            mark,
                            icon,
                            item.label.clone(),
                            trailing,
                            item.disabled_reason
                                .is_none()
                                .then(|| (self.on_action)(item.message.clone())),
                            item.reason().words().map(str::to_owned),
                            item.tone(),
                            item.detail.clone(),
                            false,
                        )
                    }
                    Row::Folder(label, _) => {
                        let mut path = self.path.clone();
                        path.push(keys[at]);
                        let expanded = self.open.starts_with(&path);
                        let toggle = self.folder_toggle(&path);
                        (
                            None,
                            None,
                            label.clone(),
                            Some(
                                widget::icon::icon((self.find_icon)(if expanded && embedded > 0 {
                                    "pan-down-symbolic"
                                } else {
                                    "pan-end-symbolic"
                                }))
                                .size(crate::menu::LABEL.letter_sized())
                                .into(),
                            ),
                            Some(toggle),
                            None,
                            RowTone::Plain,
                            None,
                            false,
                        )
                    }
                    Row::More(label, _) => (
                        None,
                        None,
                        label.clone(),
                        None,
                        self.expand(keys[at]),
                        None,
                        RowTone::Plain,
                        None,
                        true,
                    ),
                };
            // A row's second line is shortened in the minimum probe as its
            // label is (a readable run, so the narrowest width still shows a
            // word of it), but never in the preferred probe or the drawn row,
            // where it is measured whole and wraps rather than clips.
            let detail = detail.map(|detail| {
                if probe == Some(true) {
                    first_run(&detail)
                } else {
                    detail
                }
            });
            let label = if probe == Some(true) {
                label
                    .split_whitespace()
                    .next()
                    .unwrap_or(&label)
                    .chars()
                    .take(8)
                    .collect()
            } else {
                label
            };
            // What assistive technology is told of the row: its words, and
            // whether it is on, where it has a mark
            let name = label.clone();
            let standing = match &rows[at] {
                Row::Item(item) => match item.mark {
                    Some(MenuMark::Check(on) | MenuMark::Radio(on)) => Standing::Chosen(on),
                    None => Standing::Plain,
                },
                Row::Folder(_, _) | Row::More(_, _) | Row::Divider => Standing::Plain,
            };
            // The label in its style: a chosen row's, an open branch's
            // and "Show more" are emphasised, and "Show more" is underlined
            // as every Tertiary action is (rule 7); a destructive row
            // differs by its colour alone, which the one rule for a row's
            // colours gives. A second line is a caption.
            let label: Element<'static, M> = if tertiary {
                crate::menu::MORE.underlined(label).into()
            } else {
                crate::menu::label_style(branch_open || selected)
                    .text(label)
                    .class(crate::menu::row_colours(tone).label)
                    .into()
            };
            let label = match detail {
                Some(detail) => widget::column::with_children(vec![
                    label,
                    crate::menu::DETAIL.text(detail).into(),
                ])
                .into(),
                None => label,
            };
            if probe.is_some() {
                let mut pieces: Vec<Element<'static, M>> = Vec::new();
                for (width, content) in [(slots.mark_width, mark), (slots.icon_width, icon)] {
                    if let Some(width) = width {
                        pieces.push(
                            widget::container(content.unwrap_or_else(|| widget::space().into()))
                                .width(width)
                                .into(),
                        );
                    }
                }
                let mut cell = vec![label];
                if let Some(trailing) = trailing {
                    cell.push(trailing);
                }
                pieces.push(widget::row(cell).spacing(slots.gap).into());
                let row = widget::container(widget::row(pieces).spacing(slots.gap))
                    .padding(row_padding(inline))
                    .into();
                if inline && let Row::Folder(_, submenu) = &rows[at] {
                    let child = self.inside(keys[at], submenu);
                    let group =
                        menu_parts::inline_group(row, child.rows_view(embedded - 1, probe, true));
                    filling.push(inset_group(group, framed, last == Some(at), nested_inset));
                } else {
                    filling.push(row);
                }
                continue;
            }
            let row = menu_parts::row_content(slots, mark, icon, label, trailing);
            let row = ActionRow::new(row)
                .id(id.clone())
                .name(name)
                .reason(reason.clone())
                .contour(contour)
                .padding(row_padding(inline))
                .on_press_maybe(message);
            let row = if tertiary {
                row.tertiary()
            } else if branch_open {
                row.open()
            } else {
                row.selected(selected)
            };
            let row = row.said_to_be(standing).into();
            let copy_text = match &rows[at] {
                Row::Item(item) => item.copy.as_deref(),
                Row::Folder(_, _) | Row::More(_, _) | Row::Divider => None,
            };
            let row = match copy_text {
                Some(text) => Element::new(Copies {
                    content: row,
                    text: text.to_owned(),
                }),
                None => row,
            };
            let row = if let Some(reason) = reason {
                let text = reason_box(reason).expect("default text presentation");
                crate::hover_card::hover_box_owned(
                    self.owner.clone(),
                    id.clone(),
                    row,
                    text,
                    vec![Side::Right, Side::Left, Side::Above, Side::Below]
                        .into_iter()
                        .map(|side| AnchorCandidate::new(side, Alignment::CenterBounded))
                        .collect(),
                )
            } else {
                row
            };
            // A folder's row opens a menu, as any opener does. So it is told
            // whether its folder is open, which assistive technology is told by
            // it, and is a stop for the focus that comes back as the folder closes
            let folder = matches!(&rows[at], Row::Folder(_, _));
            let row = crate::popup::source(self.owner.clone(), id, row, folder, None);
            let row = match self.resting(embedded, &rows[at], keys[at]) {
                Some(message) => Element::new(Resting {
                    content: row,
                    message,
                }),
                None => row,
            };
            if inline && let Row::Folder(_, submenu) = &rows[at] {
                let child = self.inside(keys[at], submenu);
                let group =
                    menu_parts::inline_group(row, child.rows_view(embedded - 1, probe, true));
                filling.push(inset_group(group, framed, last == Some(at), nested_inset));
            } else {
                filling.push(row);
            }
        }
        groups.push(filling);
        if probe.is_some() {
            widget::column(groups.into_iter().flatten()).into()
        } else {
            menu_parts::groups(groups, || widget::divider::horizontal::light().into())
        }
    }
}

/// The width a menu's card prefers, where it is not left to its rows
#[derive(Clone, Copy, Debug, PartialEq)]
enum Preferred {
    /// This width, whatever the rows need
    Exactly(f32),
    /// What the rows need to show their words whole, and the width of the
    /// menu's source where that is more
    AtLeastSource,
}

/// Where a menu's root card opens from its source: below it or above it, from
/// the source's start or its end. The card's visible edge is on one line with
/// the source's, and its shadow reaches past that. So a source nearer the
/// window's edge than the shadow's reach has room for neither, and there the
/// card is moved inward as far as its shadow needs, and no further.
fn below_or_above() -> Vec<AnchorCandidate> {
    let on_one_line = Attachment::below(Rectangle::default()).candidates;
    let moved_inward =
        [Side::Below, Side::Above].map(|side| AnchorCandidate::new(side, Alignment::StartBounded));
    on_one_line.into_iter().chain(moved_inward).collect()
}

/// The column a scrolling menu's scrollbar takes beside its rows
const SCROLLBAR: f32 = crate::scroll::SCROLLBAR_WIDTH;

/// `child`, the card of `content`, whose forms are `variants`, with its
/// widths declared: the one place a card's widths are said. The card
/// itself fills what it is given and says no width of its own.
///
/// What the kit measures is rounded up to whole pixels, so that taking the
/// card's insets off again never offers a row a fraction less than its
/// text: the least and the preferred width the rows give, and the width of
/// a card that is no narrower than its source
/// ([`Preferred::AtLeastSource`]), which is measured from the rows too. A
/// card that is given no width prefers what its rows need and nothing
/// more. A width a caller gives exactly ([`Preferred::Exactly`]) is kept
/// as given.
///
/// `beside` is what every measured width counts beside what the rows need:
/// nothing, or the scrollbar's column. In the card that scrolls the
/// scrollbar stands there, and a row is still as wide as the rows were
/// measured to need; in the card that fits the rows have it
/// ([`Content::counted_column`]).
fn measured<'a, M: Clone + 'static>(
    child: layout::Child<'a, M>,
    content: Content<M>,
    variants: Rc<Vec<Content<M>>>,
    embedded: usize,
    beside: f32,
) -> layout::Child<'a, M> {
    let (wide, narrow, wanted) = (variants.clone(), variants.clone(), variants);
    let child = child
        .minimum_width_with(move |level, renderer, _| {
            beside + Content::probed_width(&wide, embedded, false, level, renderer)
        })
        .minimum_width_with(move |level, renderer, _| {
            beside + Content::probed_width(&narrow, embedded, true, level, renderer)
        });
    if let Some(Preferred::Exactly(width)) = content.preferred_width {
        return child.round_width_up().preferred_width(width);
    }
    child
        .preferred_width_with(move |level, renderer, _| {
            let rows = beside + Content::probed_width(&wanted, embedded, false, level, renderer);
            rows.max(content.least_width())
        })
        .round_width_up()
}

/// The box that says why a greyed row cannot be chosen: its words alone
fn reason_box<M: 'static>(
    reason: String,
) -> Result<crate::layout::Child<'static, M>, crate::layout::UnsupportedPresentation> {
    crate::hover_card::normal_text_box_with(
        reason,
        PresentationRequest::default(),
        PresentationRequest::default(),
        crate::tooltip::tip_words,
    )
}

impl<M: Clone + 'static> Content<M> {
    /// What the pointer resting on `row` (key `key`) of this menu does:
    /// open its submenu beside the menu, or close the one open beside it;
    /// nothing in a menu showing a submenu inline, or on the row whose
    /// submenu is open
    fn resting(&self, embedded: usize, row: &Row<M>, key: usize) -> Option<M> {
        let hover = self.hover.as_ref()?;
        if embedded > 0 {
            return None;
        }
        let depth = self.path.len();
        let branch = self.open.get(depth).copied();
        match row {
            Row::Folder(_, _) if branch != Some(key) => {
                let mut path = self.path.clone();
                path.push(key);
                Some((hover.on_path)(path))
            }
            Row::Item(_) | Row::More(_, _) if branch.is_some() => {
                Some((self.on_path)(self.path.clone()))
            }
            _ => None,
        }
    }
}

/// A menu row that writes `text` to the standard clipboard whenever its
/// wrapped row publishes a message, then forwards those messages unchanged.
struct Copies<'a, M> {
    content: Element<'a, M>,
    text: String,
}

/// A menu row that publishes `message` once the pointer has rested on it
/// for [`SUBMENU_DELAY`]; leaving it first cancels that
struct Resting<'a, M> {
    content: Element<'a, M>,
    message: M,
}

#[derive(Default)]
struct RestingState {
    since: Option<std::time::Instant>,
    done: bool,
}

mod resting {
    use super::{Copies, Resting, RestingState, SUBMENU_DELAY};
    use crate::forward::InChild;
    use cosmic::iced::advanced::widget::{Operation, Tree, tree};
    use cosmic::iced::advanced::{
        Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer,
    };
    use cosmic::iced::{Event, Length, Rectangle, Size, Vector};
    use cosmic::{Renderer, Theme};

    impl<M> Widget<M, Theme, Renderer> for Copies<'_, M> {
        forward_widget!(
            M,
            Theme,
            Renderer;
            children,
            diff,
            size,
            layout,
            operate,
            draw,
            mouse_interaction,
            overlay,
            drag_destinations,
            a11y_nodes
        );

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
            let mut published = Vec::new();
            let mut own = Shell::new(&mut published);
            self.content.as_widget_mut().update_in(
                &mut tree.children,
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                &mut own,
                viewport,
            );
            crate::window::forward_status(&own, shell);
            if !published.is_empty() {
                clipboard.write(
                    cosmic::iced::advanced::clipboard::Kind::Standard,
                    self.text.clone(),
                );
                for message in published {
                    shell.publish(message);
                }
            }
        }
    }

    impl<M: Clone> Widget<M, Theme, Renderer> for Resting<'_, M> {
        forward_widget!(M, Theme, Renderer; children, diff, size, layout, draw, operate, mouse_interaction, overlay, drag_destinations, a11y_nodes);
        fn tag(&self) -> tree::Tag {
            tree::Tag::of::<RestingState>()
        }
        fn state(&self) -> tree::State {
            tree::State::new(RestingState::default())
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
            let state = tree.state.downcast_mut::<RestingState>();
            let over = cursor.is_over(layout.bounds());
            match event {
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    if !over {
                        *state = RestingState::default();
                    } else if state.since.is_none() {
                        let now = std::time::Instant::now();
                        state.since = Some(now);
                        crate::frames::request(
                            shell,
                            crate::frames::Kind::Timer,
                            now + SUBMENU_DELAY,
                        );
                    }
                }
                Event::Mouse(mouse::Event::CursorLeft) => *state = RestingState::default(),
                Event::Window(cosmic::iced::window::Event::RedrawRequested(now)) => {
                    if let Some(since) = state.since
                        && over
                        && !state.done
                    {
                        if *now >= since + SUBMENU_DELAY {
                            state.done = true;
                            shell.publish(self.message.clone());
                        } else {
                            crate::frames::request(
                                shell,
                                crate::frames::Kind::Timer,
                                since + SUBMENU_DELAY,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn inset_group<M: 'static>(
    group: Element<'static, M>,
    nested: bool,
    last: bool,
    inset: f32,
) -> Element<'static, M> {
    if !nested {
        return group;
    }
    widget::container(group)
        .width(Length::Fill)
        .padding(cosmic::iced::Padding {
            top: 0.0,
            left: inset,
            right: inset,
            bottom: if last { inset } else { 0.0 },
        })
        .into()
}

/// The supported presentation catalogue for the menu component.
pub fn menu_family() -> PresentationFamily {
    let normal = Presentation::default();
    PresentationFamily::new(normal, vec![normal])
}

#[cfg(test)]
mod presentation_tests {
    use super::*;
    use crate::layout::{Detail, Emphasis};
    use crate::test_renderer::renderer;

    #[test]
    fn menu_rejects_unsupported_defaults_and_honours_instance_override() {
        let family = menu_family();
        let emphasis = PresentationRequest {
            emphasis: Some(Emphasis::Emphasised),
            detail: None,
        };
        assert!(
            family
                .resolve(PresentationRequest::default(), emphasis)
                .is_err()
        );
        let normal = PresentationRequest {
            emphasis: Some(Emphasis::Normal),
            detail: None,
        };
        assert_eq!(
            family.resolve(normal, emphasis).unwrap(),
            Presentation::default()
        );
        assert!(
            family
                .resolve(
                    PresentationRequest {
                        emphasis: None,
                        detail: Some(Detail::Verbose)
                    },
                    PresentationRequest::default()
                )
                .is_err()
        );
    }
    #[test]
    fn family_preference_is_overrideable_without_changing_the_useful_floor() {
        let renderer = renderer();
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        let measure = |width: Option<f32>| {
            let menu = Menu::new().item(crate::menu::MenuItem {
                label: "Short".into(),
                message: (),
                icon: None,
                shortcut: None,
                mark: None,
                disabled_reason: None,
                destructive: false,
                detail: None,
                copy: None,
            });
            let surface = MenuSurface::new(menu, icon, Anchors::default(), "width-policy".into());
            let surface = if let Some(width) = width {
                surface.preferred_width(width)
            } else {
                surface
            };
            surface
                .panels(Id::new("source"), vec![], |_| (), |_| ())
                .remove(0)
                .stages
                .remove(0)
                .content
                .query(Level::Preferred, &renderer)
        };
        let natural = measure(None);
        let family = measure(Some(240.0));
        let instance = measure(Some(180.0));
        let shadow = crate::popup_surface::shadow_padding();
        let chrome = shadow.left + shadow.right;
        assert!(natural.preferred.width < instance.preferred.width);
        assert_eq!(family.preferred.width, 240.0 + chrome);
        assert_eq!(instance.preferred.width, 180.0 + chrome);
        assert_eq!(family.minimum.width, instance.minimum.width);
        assert_eq!(family.minimum.width, natural.minimum.width);
    }

    #[test]
    fn choice_rows_drop_radio_gutters_but_preserve_checkbox_alignment() {
        use cosmic::iced::advanced::{
            Layout, Widget,
            widget::{Operation, Tree},
        };
        let renderer = renderer();
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        #[derive(Default)]
        struct Labels(Vec<Rectangle>);
        impl Operation for Labels {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }
            fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
                if text == "First" || text == "Second" {
                    self.0.push(bounds);
                }
            }
        }
        let measure = |choice_rows: bool, second_mark: MenuMark| {
            let item = |label: &str, mark| crate::menu::MenuItem {
                label: label.into(),
                message: (),
                icon: None,
                shortcut: None,
                mark: Some(mark),
                disabled_reason: None,
                destructive: false,
                detail: None,
                copy: None,
            };
            let menu = Menu::new()
                .item(item("First", MenuMark::Radio(true)))
                .item(item("Second", second_mark));
            let mut surface =
                MenuSurface::new(menu, icon, Anchors::default(), "choice-test".into());
            if choice_rows {
                surface = surface.choice_rows();
            }
            let panel = surface
                .panels(Id::new("choice-source"), vec![], |_| (), |_| ())
                .remove(0);
            let mut root = layout::stages(panel.stages);
            let mut tree = Tree::empty();
            let node = root.layout(
                &mut tree,
                &renderer,
                &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, Size::new(320.0, 300.0)),
            );
            assert!(root.selection().unwrap().is_ok());
            let mut labels = Labels::default();
            root.operate(&mut tree, Layout::new(&node), &renderer, &mut labels);
            assert_eq!(labels.0.len(), 2);
            assert_eq!(
                labels.0[0].x, labels.0[1].x,
                "every row shares its label origin"
            );
            labels.0[0].x
        };
        let marks = measure(false, MenuMark::Radio(false));
        let choices = measure(true, MenuMark::Radio(false));
        assert_eq!(
            marks - choices,
            24.0,
            "the optional 16px mark slot and 8px gap are absent"
        );
        assert_eq!(
            measure(true, MenuMark::Check(false)),
            marks,
            "a mixed menu still reserves its checkbox slot"
        );
    }

    #[test]
    fn selected_radio_has_the_same_semibold_label_and_wash_with_or_without_its_mark_column() {
        use cosmic::iced::advanced::{
            Layout, Shell, Widget, mouse,
            renderer::Headless,
            widget::{Operation, Tree},
        };
        use cosmic::iced::{Color, Event};
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        #[derive(Default)]
        struct Label(Option<Rectangle>);
        impl Operation for Label {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }
            fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
                if text == "A selected menu choice" {
                    self.0 = Some(bounds);
                }
            }
        }
        let render = |choice_rows: bool| {
            let mut renderer = renderer();
            let item = crate::menu::MenuItem {
                label: "A selected menu choice".into(),
                message: (),
                icon: None,
                shortcut: None,
                mark: Some(MenuMark::Radio(true)),
                disabled_reason: None,
                destructive: false,
                detail: None,
                copy: None,
            };
            let mut surface = MenuSurface::new(
                Menu::new().item(item),
                icon,
                Anchors::default(),
                "selection".into(),
            );
            if choice_rows {
                surface = surface.choice_rows();
            }
            let panel = surface
                .panels(Id::new("source"), vec![], |_| (), |_| ())
                .remove(0);
            let mut view = layout::stages(panel.stages);
            let mut tree = Tree::empty();
            let size = Size::new(320.0, 100.0);
            let node = view.layout(
                &mut tree,
                &renderer,
                &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, size),
            );
            assert!(view.selection().unwrap().is_ok());
            let mut label = Label::default();
            view.operate(&mut tree, Layout::new(&node), &renderer, &mut label);
            let bounds = label.0.expect("selected label in native tree");
            view.update(
                &mut tree,
                &Event::Window(cosmic::iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                )),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Shell::new(&mut Vec::new()),
                &Rectangle::with_size(size),
            );
            view.draw(
                &tree,
                &mut renderer,
                &cosmic::Theme::light(),
                &cosmic::iced::advanced::renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &Rectangle::with_size(size),
            );
            let pixels = renderer.screenshot(Size::new(320, 100), 1.0, Color::WHITE);
            let mut label_pixels = Vec::new();
            for y in bounds.y as usize..bounds.y as usize + bounds.height as usize {
                for x in bounds.x as usize..bounds.x as usize + 100 {
                    label_pixels.extend_from_slice(&pixels[(y * 320 + x) * 4..][..4]);
                }
            }
            (bounds, label_pixels)
        };
        let (marked, marked_pixels) = render(false);
        let (unmarked, unmarked_pixels) = render(true);
        assert_eq!(
            marked.x - unmarked.x,
            24.0,
            "choice_rows removes only the mark gutter"
        );
        assert_eq!(
            marked_pixels, unmarked_pixels,
            "the default radio selection matches the explicitly semibold no-mark selection, including its grey wash and accent text"
        );
    }

    #[test]
    fn side_open_title_is_semibold_and_muted_while_its_selected_choice_keeps_the_grey_wash() {
        use cosmic::iced::advanced::{
            Layout, Shell, mouse,
            renderer::Headless,
            widget::{Operation, Tree},
        };
        use cosmic::iced::{Color, Event};
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        #[derive(Default)]
        struct Labels(HashMap<String, Rectangle>);
        impl Operation for Labels {
            fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
                visit(self);
            }
            fn text(&mut self, _: Option<&Id>, bounds: Rectangle, text: &str) {
                self.0.insert(text.into(), bounds);
            }
        }
        let paint = |mut element: Element<'static, ()>| {
            let mut renderer = renderer();
            let mut tree = Tree::new(element.as_widget());
            let size = Size::new(200.0, 120.0);
            let node = element.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, size),
            );
            let mut labels = Labels::default();
            element
                .as_widget_mut()
                .operate(&mut tree, Layout::new(&node), &renderer, &mut labels);
            element.as_widget_mut().update(
                &mut tree,
                &Event::Window(cosmic::iced::window::Event::RedrawRequested(
                    std::time::Instant::now(),
                )),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut Shell::new(&mut Vec::new()),
                &Rectangle::with_size(size),
            );
            element.as_widget().draw(
                &tree,
                &mut renderer,
                &cosmic::Theme::light(),
                &cosmic::iced::advanced::renderer::Style::default(),
                Layout::new(&node),
                mouse::Cursor::Unavailable,
                &Rectangle::with_size(size),
            );
            (
                renderer.screenshot(Size::new(200, 120), 1.0, Color::WHITE),
                labels.0,
            )
        };
        let item = crate::menu::MenuItem {
            label: "High".into(),
            message: (),
            icon: None,
            shortcut: None,
            mark: Some(MenuMark::Radio(true)),
            disabled_reason: None,
            destructive: false,
            detail: None,
            copy: None,
        };
        let content = Content {
            menu: Menu::new().folder("Effort", Menu::new().item(item)),
            find_icon: icon,
            owner: Owner::Anchors(Anchors::default()),
            namespace: "side-open".into(),
            path: vec![],
            open: vec![row_key("Effort", true, 0)],
            on_path: Rc::new(|_| ()),
            on_action: Rc::new(|_| ()),
            whole_row_choices: true,
            row_gap: RowSlots::default().gap,
            source: Id::new("source"),
            preferred_width: None,
            hover: None,
            disclosure: None,
            reveal: Reveal::State,
        };
        let (side, side_labels) = paint(content.rows_view(0, None, false));
        let reference = ActionRow::new(menu_parts::row_content(
            RowSlots::default(),
            None,
            None,
            crate::menu::CHOSEN.text("Effort").into(),
            None,
        ))
        .open()
        .on_press(())
        .into();
        let (reference, reference_labels) = paint(reference);
        let crop = |pixels: &[u8], bounds: Rectangle| {
            let mut result = Vec::new();
            for y in bounds.y as usize..bounds.y as usize + bounds.height as usize {
                for x in bounds.x as usize..bounds.x as usize + 100 {
                    result.extend_from_slice(&pixels[(y * 200 + x) * 4..][..4]);
                }
            }
            result
        };
        assert_eq!(
            crop(&side, side_labels["Effort"]),
            crop(&reference, reference_labels["Effort"]),
            "a logical side-open title has the explicit semibold label and muted-fill appearance"
        );
        let (inline, labels) = paint(content.rows_view(1, None, false));
        let pixel = |x: usize, y: usize| &inline[(y * 200 + x) * 4..][..4];
        let selected = pixel(120, labels["High"].center_y() as usize);
        let title = pixel(120, labels["Effort"].center_y() as usize);
        assert_eq!(selected[0], selected[1]);
        assert_eq!(
            selected[1], selected[2],
            "the selected option retains its grey wash"
        );
        assert_ne!(
            selected, title,
            "selection and the open title remain separate states"
        );
    }

    #[test]
    fn a_scrolling_menus_scrollbar_does_not_cover_the_inline_frames_right_border() {
        use cosmic::iced::Color;
        use cosmic::iced::advanced::{Layout, mouse, renderer::Headless, widget::Tree};
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        let item = |label: &str| crate::menu::MenuItem {
            label: label.into(),
            message: (),
            icon: None,
            shortcut: None,
            mark: None,
            disabled_reason: None,
            destructive: false,
            detail: None,
            copy: None,
        };
        let mut inner = Menu::new();
        for n in 0..12 {
            inner = inner.item(item(&format!("Choice {n}")));
        }
        let content = Content {
            menu: Menu::new().folder("View", inner),
            find_icon: icon,
            owner: Owner::Anchors(Anchors::default()),
            namespace: "frame".into(),
            path: vec![],
            open: vec![row_key("View", true, 0)],
            on_path: Rc::new(|_| ()),
            on_action: Rc::new(|_| ()),
            whole_row_choices: false,
            row_gap: RowSlots::default().gap,
            source: Id::new("source"),
            preferred_width: None,
            hover: None,
            disclosure: None,
            reveal: Reveal::State,
        };
        let (w, h) = (240usize, 150usize);
        let mut renderer = renderer();
        let theme = cosmic::Theme::light();
        let mut element = content.view(true, 1);
        let mut tree = Tree::new(element.as_widget());
        let size = Size::new(w as f32, h as f32);
        let node = element.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &cosmic::iced::advanced::layout::Limits::new(Size::ZERO, size),
        );
        element.as_widget().draw(
            &tree,
            &mut renderer,
            &theme,
            &cosmic::iced::advanced::renderer::Style::default(),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &Rectangle::with_size(size),
        );
        let pixels = renderer.screenshot(Size::new(w as u32, h as u32), 1.0, Color::WHITE);
        let frame = crate::look::Look::normal().border(&theme, crate::look::State::Focused);
        let c = frame.color;
        let near = |p: &[u8]| {
            let d = |a: u8, b: f32| (f32::from(a) - b * 255.0).abs();
            d(p[0], c.r) < 3.0 && d(p[1], c.g) < 3.0 && d(p[2], c.b) < 3.0
        };
        // Down the middle of the title and its rows, the border colour is
        // drawn at both the left and the right of the frame
        let row = h / 2;
        let xs: Vec<usize> = (0..w)
            .filter(|x| near(&pixels[(row * w + x) * 4..][..4]))
            .collect();
        assert!(
            xs.iter().any(|x| *x < w / 4) && xs.iter().any(|x| *x > w / 2),
            "the frame's border shows on both sides: {xs:?}"
        );
    }

    #[test]
    fn real_menu_box_queries_and_commits_native_geometry() {
        use cosmic::iced::Size;
        use cosmic::iced::advanced::{Widget, layout as native_layout, widget::Tree};
        let mut renderer = renderer();
        let item = crate::menu::MenuItem {
            label: "Open item".into(),
            message: (),
            icon: None,
            shortcut: None,
            mark: Some(MenuMark::Check(true)),
            disabled_reason: None,
            destructive: false,
            detail: None,
            copy: None,
        };
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        let surface = MenuSurface::new(
            Menu::new().item(item),
            icon,
            Anchors::default(),
            "test-menu".into(),
        );
        let mut panels = surface.panels(Id::new("source"), vec![], |_| (), |_| ());
        let mut stages = panels.remove(0).stages;
        let stage = stages.remove(0);
        let scrolling = stages.remove(0);
        assert_eq!(stage.content.presentation(), Some(Presentation::default()));
        let shadow = crate::popup_surface::shadow_padding();
        let minimum_width = stage
            .content
            .query(Level::Preferred, &renderer)
            .minimum
            .width;
        assert!(
            minimum_width > shadow.left + shadow.right + 24.0,
            "the native useful minimum includes its readable label and mark gutter"
        );
        assert!(
            minimum_width < 233.0,
            "this ordinary wrapped menu fits the narrow composer window including shadow"
        );
        assert!(
            stage
                .content
                .query_at(Level::Preferred, &renderer, Size::new(233.0, 300.0))
                .is_ok()
        );
        assert!(
            stage
                .content
                .query_at(
                    Level::Preferred,
                    &renderer,
                    Size::new(minimum_width - 1.0, 300.0)
                )
                .is_err()
        );
        let available = Size::new(minimum_width, 300.0);
        let expected = stage
            .content
            .query_at(Level::Preferred, &renderer, available)
            .unwrap();
        assert_eq!(expected.size.width, minimum_width);
        let inner = &expected.children[0];
        assert_eq!(
            inner.position,
            cosmic::iced::Point::new(shadow.left, shadow.top)
        );
        assert_eq!(
            inner.geometry.size.width,
            minimum_width - shadow.left - shadow.right
        );
        assert_eq!(
            expected.size.height,
            inner.geometry.size.height + shadow.top + shadow.bottom
        );
        let anchor = Rectangle::new(cosmic::iced::Point::new(0.0, 10.0), Size::new(20.0, 20.0));
        let window = Rectangle::with_size(Size::new(minimum_width, 300.0));
        let placed = layout::choose_attached(
            std::slice::from_ref(&stage),
            &renderer,
            window,
            &Attachment::below(anchor),
        )
        .unwrap();
        assert!(placed.bounds.x >= window.x);
        assert!(placed.bounds.y >= window.y);
        assert!(placed.bounds.x + placed.bounds.width <= window.width);
        assert!(placed.bounds.y + placed.bounds.height <= window.height);
        let mut root = crate::layout::stages(vec![stage]);
        let mut tree = Tree::empty();
        let node = root.layout(
            &mut tree,
            &renderer,
            &native_layout::Limits::new(Size::ZERO, available),
        );
        assert_eq!(
            root.selection().unwrap().as_ref().unwrap().geometry,
            expected
        );
        assert_eq!(node.children()[0].size(), expected.size);
        root.draw(
            &tree,
            &mut renderer,
            &cosmic::Theme::light(),
            &cosmic::iced::advanced::renderer::Style::default(),
            cosmic::iced::advanced::Layout::new(&node),
            cosmic::iced::advanced::mouse::Cursor::Unavailable,
            &Rectangle::with_size(available),
        );
        let minimum_height = 72.0 + shadow.top + shadow.bottom;
        // The card that scrolls is wider by its scrollbar's column, which
        // stands beside the rows
        let minimum_width = minimum_width + SCROLLBAR;
        assert_eq!(
            scrolling.content.query(Level::Mild, &renderer).minimum,
            Size::new(minimum_width, minimum_height)
        );
        assert!(
            scrolling
                .content
                .query_at(
                    Level::Mild,
                    &renderer,
                    Size::new(minimum_width, minimum_height - 1.0)
                )
                .is_err()
        );
        let available = Size::new(minimum_width, minimum_height);
        let expected = scrolling
            .content
            .query_at(Level::Mild, &renderer, available)
            .unwrap();
        let mut root = layout::stages(vec![scrolling]);
        let node = root.layout(
            &mut Tree::empty(),
            &renderer,
            &native_layout::Limits::new(Size::ZERO, available),
        );
        assert_eq!(
            root.selection().unwrap().as_ref().unwrap().geometry,
            expected
        );
        assert_eq!(node.children()[0].size(), available);
    }
    #[test]
    fn menu_action_activates_after_native_view_rebuilds() {
        use cosmic::iced::Event;
        use cosmic::iced::advanced::mouse;
        use cosmic::iced::advanced::widget::{Operation, operation};
        use cosmic::iced::runtime::{UserInterface, user_interface};
        struct Find {
            id: Id,
            bounds: Option<Rectangle>,
        }
        impl Operation for Find {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }
            fn focusable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                _: &mut dyn operation::Focusable,
            ) {
                if id == Some(&self.id) {
                    self.bounds = Some(bounds);
                }
            }
        }
        fn icon(name: &'static str) -> widget::icon::Handle {
            widget::icon::from_name(name).handle()
        }
        fn view(anchors: &Anchors) -> crate::popup::Host<'static, bool> {
            let item = crate::menu::MenuItem {
                label: "Open item".into(),
                message: true,
                icon: None,
                shortcut: None,
                mark: None,
                disabled_reason: None,
                destructive: false,
                detail: None,
                copy: None,
            };
            let trigger = anchors.trigger("source", widget::space().width(40).height(20));
            let panels = MenuSurface::new(
                Menu::new().item(item),
                icon,
                anchors.clone(),
                "test-menu".into(),
            )
            .panels(Id::new("source"), vec![], |_| false, |message| message);
            crate::popup::host(trigger)
                .anchors(anchors.clone())
                .chain(panels)
        }
        let mut renderer = renderer();
        let anchors = Anchors::default();
        let size = Size::new(400.0, 300.0);
        let mut ui = UserInterface::build(
            view(&anchors),
            size,
            user_interface::Cache::new(),
            &mut renderer,
        );
        let mut find = Find {
            id: row_id("test-menu", &[], row_key("Open item", false, 0)),
            bounds: None,
        };
        ui.operate(&renderer, &mut find);
        let point = find.bounds.expect("native menu action").center();
        let mut cache = ui.into_cache();
        let mut messages = Vec::new();
        for event in [
            Event::Mouse(mouse::Event::CursorMoved { position: point }),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ] {
            let mut ui = UserInterface::build(view(&anchors), size, cache, &mut renderer);
            ui.update(
                &[event],
                mouse::Cursor::Available(point),
                &mut renderer,
                &mut cosmic::iced::advanced::clipboard::Null,
                &mut messages,
            );
            cache = ui.into_cache();
        }
        assert_eq!(messages, vec![true]);
    }
}

#[cfg(test)]
#[path = "menu_adaptive_tests.rs"]
mod adaptive_tests;
#[cfg(test)]
#[path = "menu_detail_tests.rs"]
mod detail_tests;
#[cfg(test)]
#[path = "menu_more_tests.rs"]
mod more_tests;
