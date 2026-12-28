// SPDX-License-Identifier: GPL-3.0-only
//! Every crate of the workspace denies the lints that keep panics out of an
//! app (the README's "No panic paths"), the same ones in each, and the code
//! excepted from them is the code listed in [`EXCEPTED`].
//!
//! Cargo has no place where the lints are said once: what each `lib.rs`
//! carries is a copy, and this holds the copies together. It reads the
//! crates' sources and builds none of them, so it could stand in any crate;
//! it is here since this is the crate that depends on most of the others,
//! and CI runs its tests for every change.

use std::path::{Path, PathBuf};

use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Item, Lit, Meta, Token, Type};

/// The lints, by their names in Clippy
const LINTS: [&str; 8] = [
    "unwrap_used",
    "expect_used",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
    "indexing_slicing",
    "string_slice",
];

// What cures the excepted code: a stage of the work, or the type that it
// lacks. Each is the `reason` at its sites, word for word

const CONTENT: &str = "the content crate's types: what a range or a leaf is of";
const FORMULA: &str = "the assembly's formulas: a formula and its slot are one record";
const KEYED_ITEMS: &str = "the keyed items of the list's design: a group is a record with a key";
const LIST: &str = "the list's redesign";
const MENUS: &str = "the menus' rebuild as attached surfaces";
const PRESENTATION: &str = "a presentation valid by its type, in the layout's interface";
const SEGMENTED: &str = "the segmented control as the kit's own";
const TAB_STRIP: &str = "the tab strip's rebuild as the kit's own";

/// Everything excepted: the module or item, the lints it is excepted from,
/// and what ends the exception. The list only shrinks. In a module
/// that stands here nobody sees a new site of its lints; everywhere else
/// Clippy does.
///
/// An exception stands at the items that fail, where they can be named one
/// by one; it stands at the module only where the failing sites run through
/// most of it, so that naming them would name the module. A module inside an
/// excepted one denies the lints again where it passes; where it does not,
/// it stands here too.
const EXCEPTED: &[(&str, &[&str], &str)] = &[
    (
        "household_content::blocks",
        &["indexing_slicing", "string_slice"],
        CONTENT,
    ),
    (
        "household_content::blocks::testing",
        &["indexing_slicing"],
        CONTENT,
    ),
    (
        "household_content::display",
        &["indexing_slicing", "string_slice"],
        CONTENT,
    ),
    (
        "household_content::inline::InlineContent::push",
        &["string_slice"],
        CONTENT,
    ),
    ("household_content::maths", &["string_slice"], CONTENT),
    (
        "household_content::syntax",
        &["indexing_slicing", "string_slice"],
        CONTENT,
    ),
    (
        "household_widgets::content::inline_box::Assembly::fit",
        &["indexing_slicing"],
        FORMULA,
    ),
    (
        "household_widgets::content::inline_box::Assembly::slice",
        &["string_slice"],
        CONTENT,
    ),
    (
        "household_widgets::content::inline_box::InlineText::assemble",
        &["string_slice"],
        CONTENT,
    ),
    (
        "household_widgets::content::shape_spans",
        &["string_slice"],
        CONTENT,
    ),
    (
        "household_widgets::focus_regions::<Regions as Widget>::update",
        &["indexing_slicing"],
        KEYED_ITEMS,
    ),
    (
        "household_widgets::menu_surface::Content::panel",
        &["indexing_slicing"],
        MENUS,
    ),
    (
        "household_widgets::menu_surface::Content::rows_view",
        &["expect_used"],
        PRESENTATION,
    ),
    (
        "household_widgets::menu_surface::Content::rows_view",
        &["indexing_slicing"],
        MENUS,
    ),
    (
        "household_widgets::menu_surface::Content::stages",
        &["expect_used"],
        PRESENTATION,
    ),
    ("household_widgets::popup", &["indexing_slicing"], MENUS),
    (
        "household_widgets::scroll_list::geometry",
        &["indexing_slicing"],
        LIST,
    ),
    (
        "household_widgets::segmented_control::<Control as Widget>",
        &["indexing_slicing"],
        SEGMENTED,
    ),
    (
        "household_widgets::tab_strip",
        &["indexing_slicing"],
        TAB_STRIP,
    ),
    (
        "household_widgets::tabs::Model::select",
        &["indexing_slicing"],
        TAB_STRIP,
    ),
    (
        "household_widgets::tabs::Model::selected_range",
        &["indexing_slicing"],
        TAB_STRIP,
    ),
    (
        "household_widgets::tabs::compact_with_tip",
        &["indexing_slicing"],
        TAB_STRIP,
    ),
    (
        "household_widgets::tabs::native_bar",
        &["expect_used"],
        TAB_STRIP,
    ),
];

#[test]
fn only_what_is_listed_is_excepted_from_the_lints() {
    let mut found = Vec::new();
    for (name, folder) in crates() {
        let mut reader = Reader {
            place: Vec::new(),
            folders: Folders::default(),
            covered: Vec::new(),
            found: &mut found,
        };
        let source = folder.join("src/lib.rs");
        reader.module(name.replace('-', "_"), Vec::new(), Body::Folder(source));
    }
    let mut listed: Vec<_> = EXCEPTED
        .iter()
        .map(|&(place, lints, stage)| Exception::new(place.to_owned(), lints, stage.to_owned()))
        .collect();
    found.sort();
    listed.sort();
    let only_in = |these: &[Exception], those: &[Exception]| -> String {
        let new = these.iter().filter(|this| !those.contains(this));
        new.map(|this| format!("\n    {this:?}")).collect()
    };
    assert!(
        found == listed,
        "the exceptions in the sources are not those of EXCEPTED\nin the sources only:{}\nin EXCEPTED only:{}",
        only_in(&found, &listed),
        only_in(&listed, &found),
    );
}

#[test]
fn every_crate_denies_the_same_panicking_lints() {
    // The condition with the lints: under another, they would be off in a
    // build that an app runs
    let lints = LINTS.map(|lint| format!("clippy::{lint}")).join(",");
    let denies = format!("not(test),deny({lints})");
    for (name, folder) in crates() {
        let file = parsed(&folder.join("src/lib.rs"));
        let heads: Vec<_> = file
            .attrs
            .iter()
            .filter_map(|attribute| match &attribute.meta {
                Meta::List(list) if list.path.is_ident("cfg_attr") => Some(closed_up(&list.tokens)),
                _ => None,
            })
            .collect();
        assert!(
            heads.contains(&denies),
            "{name}'s lib.rs has no `cfg_attr({denies})`, but {heads:?}"
        );
    }
}

/// The crates of the workspace: their names and folders
fn crates() -> Vec<(String, PathBuf)> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates: Vec<_> = std::fs::read_dir(here.join(".."))
        .expect("the crates")
        .map(|entry| entry.expect("a crate").path())
        .filter(|folder| folder.join("Cargo.toml").exists())
        .map(|folder| {
            let name = folder.file_name().expect("its name");
            (name.to_string_lossy().into_owned(), folder)
        })
        .collect();
    assert!(crates.len() > 1, "only {} crate found", crates.len());
    crates
}

fn parsed(path: &Path) -> syn::File {
    let source =
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    syn::parse_file(&source).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Source as one text without white space
fn closed_up(tokens: &impl ToString) -> String {
    let mut tokens = tokens.to_string();
    tokens.retain(|c| !c.is_whitespace());
    tokens
}

/// What an attribute sets the lints it names to
struct Level {
    /// `allow`, `expect` or `warn`, with which a build passes, not `deny` or
    /// `forbid`
    excepts: bool,
    /// Those of [`LINTS`] it names
    lints: Vec<String>,
    reason: String,
}

/// The levels `meta` sets outside tests
fn levels(meta: &Meta) -> Vec<Level> {
    let Meta::List(list) = meta else {
        return Vec::new();
    };
    let inside = || {
        list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .expect("an attribute's list")
            .into_iter()
    };
    if list.path.is_ident("cfg_attr") {
        let mut inside = inside();
        let when = inside.next().expect("a condition");
        if is_test(&when) {
            return Vec::new();
        }
        return inside.flat_map(|meta| levels(&meta)).collect();
    }
    let excepts = ["allow", "expect", "warn"]
        .iter()
        .any(|level| list.path.is_ident(level));
    if !excepts && !list.path.is_ident("deny") && !list.path.is_ident("forbid") {
        return Vec::new();
    }
    let mut level = Level {
        excepts,
        lints: Vec::new(),
        reason: String::new(),
    };
    for meta in inside() {
        match &meta {
            Meta::Path(path) => {
                let names: Vec<_> = path.segments.iter().map(|s| s.ident.to_string()).collect();
                match names.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                    // Clippy's group that holds them all
                    ["clippy", "restriction"] => level.lints.extend(LINTS.map(str::to_owned)),
                    ["clippy", lint] if LINTS.contains(&lint) => level.lints.push(lint.to_owned()),
                    _ => {}
                }
            }
            Meta::NameValue(reason) if reason.path.is_ident("reason") => {
                level.reason = text(&reason.value);
            }
            _ => {}
        }
    }
    if level.lints.is_empty() {
        return Vec::new();
    }
    vec![level]
}

fn text(value: &Expr) -> String {
    match value {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Str(text),
            ..
        }) => text.value(),
        _ => panic!("an attribute's value that is not a string"),
    }
}

/// Whether a condition holds in tests only: `test`, or `all(test, ..)`
fn is_test(condition: &Meta) -> bool {
    match condition {
        Meta::Path(path) => path.is_ident("test"),
        Meta::List(list) if list.path.is_ident("all") => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|all| all.iter().any(is_test)),
        _ => false,
    }
}

/// Whether an item is built for tests only
fn only_for_tests(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        attribute.path().is_ident("cfg")
            && attribute
                .parse_args::<Meta>()
                .is_ok_and(|when| is_test(&when))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Exception {
    place: String,
    lints: Vec<String>,
    stage: String,
}

impl Exception {
    /// Its lints in one order, so that no list of them has to keep one
    fn new(place: String, lints: &[impl ToString], stage: String) -> Self {
        let mut lints: Vec<_> = lints.iter().map(ToString::to_string).collect();
        lints.sort();
        Self {
            place,
            lints,
            stage,
        }
    }
}

/// Where the files are that the `mod` lines of a module name
#[derive(Clone, Default)]
struct Folders {
    /// By the module's name
    named: PathBuf,
    /// By a `#[path]`
    by_path: PathBuf,
}

/// What a module holds
enum Body<'a> {
    Items(&'a [Item]),
    /// The items of a file, whose own modules are in the folder of its name
    File(PathBuf),
    /// The items of a file that stands for its folder, where its own modules
    /// are: `lib.rs`, `mod.rs`, or a `#[path]`'s
    Folder(PathBuf),
}

/// Reads a crate as the compiler does, from its `lib.rs` through its `mod`
/// lines, and leaves out what is only built for tests, as the attribute that
/// denies the lints does
struct Reader<'a> {
    /// The path of what is being read
    place: Vec<String>,
    folders: Folders,
    /// The lints the module being read is excepted from, each with its stage
    covered: Vec<(String, String)>,
    found: &'a mut Vec<Exception>,
}

impl Reader<'_> {
    fn found(&mut self, lints: &[impl ToString], stage: String) {
        let place = self.place.join("::");
        self.found.push(Exception::new(place, lints, stage));
    }

    /// Read a part named `name`, unless it is built for tests only
    fn part(&mut self, name: String, attributes: &[Attribute], read: impl FnOnce(&mut Self)) {
        if !only_for_tests(attributes) {
            self.place.push(name);
            read(self);
            self.place.pop();
        }
    }

    fn module(&mut self, name: String, mut attributes: Vec<Attribute>, body: Body<'_>) {
        let read;
        let (folders, items) = match &body {
            Body::Items(items) => {
                let named = self.folders.named.join(&name);
                let by_path = named.clone();
                (Folders { named, by_path }, *items)
            }
            Body::File(path) | Body::Folder(path) => {
                read = parsed(path);
                attributes.extend(read.attrs.iter().cloned());
                let by_path = path.parent().expect("a file's folder").to_owned();
                let named = match body {
                    Body::Folder(_) => by_path.clone(),
                    _ => by_path.join(&name),
                };
                (Folders { named, by_path }, &read.items[..])
            }
        };
        let own: Vec<_> = attributes.iter().flat_map(|a| levels(&a.meta)).collect();
        let outer_folders = std::mem::replace(&mut self.folders, folders);
        let outer_covered = self.covered.clone();
        // A lint this module names is no longer as the modules round it have
        // it; one it does not name is
        self.covered
            .retain(|(lint, _)| !own.iter().any(|level| level.lints.contains(lint)));
        self.part(name, &attributes, |this| {
            for (lint, stage) in this.covered.clone() {
                this.found(&[lint], stage);
            }
            for level in own.into_iter().filter(|level| level.excepts) {
                let lints = level.lints.iter().cloned();
                this.covered
                    .extend(lints.map(|lint| (lint, level.reason.clone())));
                this.found(&level.lints, level.reason);
            }
            for item in items {
                this.visit_item(item);
            }
        });
        self.folders = outer_folders;
        self.covered = outer_covered;
    }
}

impl<'ast> Visit<'ast> for Reader<'_> {
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if only_for_tests(&module.attrs) {
            return;
        }
        let name = module.ident.to_string();
        let path = module
            .attrs
            .iter()
            .find_map(|attribute| match &attribute.meta {
                Meta::NameValue(path) if path.path.is_ident("path") => Some(text(&path.value)),
                _ => None,
            });
        let body = match (&module.content, path) {
            (Some((_, items)), _) => Body::Items(items),
            (None, Some(path)) => Body::Folder(self.folders.by_path.join(path)),
            (None, None) => {
                let file = self.folders.named.join(format!("{name}.rs"));
                if file.exists() {
                    Body::File(file)
                } else {
                    Body::Folder(self.folders.named.join(&name).join("mod.rs"))
                }
            }
        };
        self.module(name, module.attrs.clone(), body);
    }

    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        self.part(function.sig.ident.to_string(), &function.attrs, |this| {
            visit::visit_item_fn(this, function);
        });
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        self.part(function.sig.ident.to_string(), &function.attrs, |this| {
            visit::visit_impl_item_fn(this, function);
        });
    }

    fn visit_item_impl(&mut self, block: &'ast syn::ItemImpl) {
        let last = |path: &syn::Path| {
            let last = path.segments.last().expect("a path's last part");
            last.ident.to_string()
        };
        let of = match &*block.self_ty {
            Type::Path(of) => last(&of.path),
            _ => "_".to_owned(),
        };
        let name = match &block.trait_ {
            Some((_, name, _)) => format!("<{of} as {}>", last(name)),
            None => of,
        };
        self.part(name, &block.attrs, |this| {
            visit::visit_item_impl(this, block);
        });
    }

    /// An attribute anywhere but at a module, which [`Reader::module`] reads
    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        for level in levels(&attribute.meta) {
            if level.excepts {
                self.found(&level.lints, level.reason);
            }
        }
    }

    /// What a macro is given is not parsed: a lint named in it is found by
    /// its name, or by its group's
    fn visit_macro(&mut self, within: &'ast syn::Macro) {
        let tokens = closed_up(&within.tokens);
        let names = |name: &str| tokens.contains(&format!("clippy::{name}"));
        let all = names("restriction");
        let named: Vec<_> = LINTS.iter().filter(|lint| all || names(lint)).collect();
        if !named.is_empty() {
            self.found(&named, "named in a macro".to_owned());
        }
    }
}
