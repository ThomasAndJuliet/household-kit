# household-kit

Shared crates for the household's libcosmic apps (Terminal, Cerea, Lollypop, Discord, ScreenPush, the AI-usage applet). Before this, each app kept a copy of one reference. Each concern is now one crate in this workspace, used as a git dependency.

## Layout

One repository and one workspace, so the crates use each other by path at one revision and an app never pins two revisions of the household's code.

- **The base crates** (every crate but `household-widgets`) have no GUI and never depend on libcosmic or iced. Their CI job excludes the widgets crate, so it never builds libcosmic and stays fast.
- **`household-widgets`** is the shared UI framework: the widgets more than one app draws, built on libcosmic (see [its README](crates/household-widgets/README.md)). It is the only crate that needs libcosmic, through the household fork, ThomasAndJuliet/libcosmic. It came from the former household-widgets repository, with its history.
- **`household-shell`** is to come.

Apps depend on this repository's git URL for every crate, as in the next sections, and pin the commit in their own `Cargo.lock`.

| Crate | What it is for |
|---|---|
| `household-settings` | The shared settings (rule 33). There is one `shared.toml` and one file per app, looked up app file → shared → default. Writes take a lock, are atomic and keep comments. It also has the folder watch, moving a file, migration with seeding, and Open making a missing shared file. |
| `household-tones` | The tone maths: OKLab/OKLCH, the 0.94 surface cap, coloured text, the muted accent and what goes on it, and a held surface's hover/selected/pressed. It has the household's seven tones and arrangements A/B (rule 25d), APCA-W3 0.0.98G-4g contrast, and APCA's font lookup table (`required_lc`, `passes`). |
| `household-highlight` | Code colours by token class (rule 25b): scope → class, and class → colour role. The parser is `household-content`'s `highlight`. |
| `household-type` | How the rendered views set prose: the **Paper view** and the **Text view**, as the terminal's conversations set them. Fonts, sizes, line spacing, block spacing, indents, measure, code, maths and tables, as plain data, and a sample with where the terminal sets each line, for the apps' drift tests. |
| `household-wait` | Waiting without freezing (rules 40–43). It covers tiers, deadlines, stalls, cancellation, keyed waits, debounce, coalescing, ordered queues, time slices and timings. |
| `household-content` | The content model: Markdown with maths as source ranges. Maths recognition with its map back to the source, Cerea's analysis kept up to date edit by edit, the shown text of each leaf, document snapshots (streaming is an append), inline content for titles, anchors and annotations, RaTeX maths as SVG with the formula cache's rules, and syntect highlighting tokens. |
| `household-layout` | The layout engine, without a toolkit: given a tree of parts, a level and a room, where each part goes and whether it all fits. It draws and measures nothing; household-widgets is the host whose leaves are native views, and a chart can be another. |
| `household-derive` | The derive of a view's values (`Value`). An app uses it through `household_widgets::view` and never depends on it. |

## The base crates do not depend on libcosmic or iced

The apps pin different libcosmic versions, and a crate that named a libcosmic type would tie every app to one version. Every base crate is plain Rust; only `household-widgets` takes libcosmic, and it does so by upstream's URL with no revision, so that it is built with each app's own libcosmic (see its README). Its types are its own: `Srgb`/`Srgba` (convertible to and from `[f32; 3]`/`[f32; 4]`), a `Colour` role, and an `Events<T>` stream. `household-wait` uses tokio, which libcosmic's executor already runs. Keep it that way: a change that needs a widget or a theme type belongs in the app's glue.

The household's UI test harness draws the apps' own widgets, so it needs libcosmic. It is not here: it is its own repository, [ThomasAndJuliet/household-test](https://github.com/ThomasAndJuliet/household-test), which depends on libcosmic as an app does.

## Adding a crate to an app

```toml
[dependencies]
household-settings = { git = "https://github.com/ThomasAndJuliet/household-kit.git" }
household-tones = { git = "https://github.com/ThomasAndJuliet/household-kit.git" }
household-widgets = { git = "https://github.com/ThomasAndJuliet/household-kit.git" }
```

The commit is pinned by the app's `Cargo.lock`. To pick up a change, push here first, then run `cargo update -p household-tones` (or the crate concerned) in the app and commit the lock.

## The glue each app writes

Each app keeps a thin layer in its `ui` module that turns crate results into its own widgets and theme types:

- **Colours.** `fn c(s: Srgb) -> Color { Color::from_rgb(s.r, s.g, s.b) }` and the reverse.
- **Tones.** `with_surfaces(theme)` stays in the app. It walks the theme's saved JSON as the copies do now, and for each container component calls `household_tones::held_component(component, washes, !is_dark)`, writing back what it returns. The muted accent is `muted_accent(accent, dark)` and `on_muted(muted)`. Surfaces and text come from `Arrangement::tone(Surface::Card, mode)` and `Role::tone`.
- **Contrast in CI.** Each app's theme tests judge every text style (its colour, the colour behind it, its size in px and its weight) with `household_tones::passes_for(fg, bg, size, weight, TextUse::…)`. There is no flat threshold: the level comes from APCA's table by size and weight.
- **Highlight.** `household_content::highlight::lines(code, lang)` gives each line's tokens with their classes (an app with its own parser passes each token's scope names, outermost first, to `household_highlight::class_of`). The app then turns `colour(class)` into a colour: `Fixed { light, dark }` by `is_dark(plate)`, and `Muted`, `LinkStrong`, `Added` and `Removed` from its own typography. `italic(class)` sets comments in italic.
- **Settings.** The app calls the `Store` functions from a background task, never from `update` or `view` (they block). It turns `Store::watch`'s callback into a message.
- **Independently presented spinners.** Enable `household-widgets/spinner-gpu` to generate the COSMIC spinner for a native surface. On the interface’s thread, take the mark of the spinner the window would show, `busy::spinner(style).mark()`, and hand it to a worker thread, which calls `busy::raster::frames(mark, scale, ink)`. The mark is made on the interface’s thread because its size follows the interface size (16 px across beside `Interface` text at 14), and that setting is kept for each thread: a mark made on the worker would be the one for 14 whatever the setting. Select the current pose with `busy::frame_index(elapsed)`. Keep the animation origin when the window changes focus and supply that window’s faded ink while it is unfocused. The presenter owns placement, clipping, compositor callbacks and suspension. A software presenter can draw the same pose with `busy::arc_at_frame`.
- **Waits.** `let (id, events) = waits.start(spec, work);` then `Task::stream(events.map(Message::Wait))`, and in `update`, `waits.apply(event)`. The view reads `waits.get(id)` or `waits.showing()`. For `Tier::Spinner` it draws `busy::spinner(style)` for the label's own style, which sizes it to the label's letters (16 px beside `Interface` text at an interface size of 14), and the label. For `Tier::Bar` it draws the label, Cancel (the app's own Secondary button, if `cancellable`), a determinate bar from `fraction()` or a moving one, and `caption()` beneath. For `Tier::Person` it draws the label and Cancel. `Debounce::poke` and `Coalesce::push` give futures to run as `Task::future`.

## The crates in more detail

### household-settings

This is the reference that the apps copied, as it was on 15 Oct (it seeds the shared file, and Open makes it), with all its tests. Only its opening comment changed.

**Drift between the copies (checked 16 Oct).** cosmic-term's `src/household_settings.rs`, Cerea's and the reference are byte-identical. No copy has drifted. Older branches (cosmic-term `shared-settings`, `ui-batch-3`, `fix-tiny-composer`, `perf-conversation-worker`, `shared-settings-watch-test`; Cerea `shared-settings`) hold the two earlier versions, from before the follow-up.

### household-tones

- `color`: `Srgb`, `Srgba`, `Oklab`, `Oklch`, hex parsing, and Ottosson's OKLab matrices.
- `tones`: `SURFACE_LIGHTNESS`, `surface`, `over`, `text_tone`, `grey`, `dark_tone`, `MUTED_*`, `muted_accent`, `on_muted`, WCAG `luminance`/`contrast_ratio` (used only by `on_muted`), and `held_component`.
- `meaning`: `Meaning::{Success, Warning, Failure}` with `tones(ground, theme)`, which chooses among the tones that a theme has (`ThemeColours`) those that read on a ground: text, icon, contour and fill.
- `roles`: `Role` (darkest … lightest) with `mirrors()`, `FixedRole` (each of them but darkish, the ones with a colour of their own) with `tone(mode)`, `hover(surface, wash)` for darkish, `Arrangement::{A, B}` with `role(surface)`, and `text_role(size, body)`, a `FixedRole` too.
- `apca`: `apca(text, bg)`, `apca_rgb8`, and `apca_over` for translucent text. It is tested against apca-w3's own test values: #888 on #fff is Lc 63.056469930209424, and #fff on #888 is −68.54146436644962.
- `fonts`: `required_lc(size_px, weight)` and `level` read APCA's table sorted by font size. This is `byFontSize` in apca-w3's `data/LUT-GseriesMay28-2022.js`, Public Beta 0.1.7 (G), the table apcacontrast.com and ARC publish. It is interpolated linearly between size rows; a weight between columns takes the lighter one's. The result is monotonic in size, and in weight up to 700 (the table holds 800 and 900 back at small sizes). `font_lookup(lc)` ports `fontLookupAPCA`, the Lc-sorted table, for reference; it asks more at 14 and 15 px, so it is not used to judge. `required_lc_for(…, TextUse)` applies the README's notes for body, sub-fluent and spot text; a spot-only cell (777) asks Lc 30 of spot text. `max_lc` is Lc 90 above 24 px at weight 300 or more. `passes`/`passes_for` judge a style.

**Drift between the tones copies.** The reference's `tones.rs` has no muted accent. cosmic-term's and Cerea's add the muted accent, identically. cosmic-term's `with_surfaces` is the newer: it also fixes an uncapped light container whose hover is not darker than its base, and it composites with full alpha. Cerea's only redoes the states of a container it capped. The crate follows cosmic-term's. Cerea's `TEXT_DARKEST` (L 0.25 → #222222) and `TEXT_DARK` (L 0.45 → #555555) are rule 25a's tones. Rule 25d replaced them with `Role::Darkest` #222222 and `Role::Dark` #525252, so they are not in the crate; `grey` and `dark_tone` are.

### household-highlight

The table is the same in the reference, Cerea's prose-render and cosmic-term's thread view. The crate takes cosmic-term's one extra scope (`punctuation.definition.comment` → Comment). The language aliases, `#!` clues and file-name rules differ between the copies (cosmic-term's are the richest). Terminal's, with syntect, are `household-content`'s `highlight`.

### household-content

The source text is the document; everything else is derived from it and addressed into it by byte range. The boxes that shape and draw content are household-widgets', not here.

- `maths`: Terminal's recognition of formulas (`\(…\)`, `\[…\]`, `$$…$$` and 26 bare environments including `cases`; a display formula's lines are joined so that Markdown never reads them, with a marker absent from the text for each line break). Every rewrite is recorded, so every range maps back to the bytes written, and the quotation marks and indent of a joined line are prefixes. It also says which lines start inside something (a fence, a formula, the lines a formula's opening mark looked through), which the incremental analysis needs.
- `syntax`, `blocks`, `display`: Cerea's analysis (leaves, containers, inline elements), its re-parse a block at a time with the differential test, and each leaf's shown text with source offsets mapped to shown ones and back. Moved from Cerea, which uses them from here. A display formula on lines of its own is a leaf of its own.
- `Dialect`: `Document` (Cerea: front matter, a line break in a paragraph a space, `<u>`, `<mark>`, `==…==`) and `Chat` (Terminal: line breaks kept, GitHub's blockquote tags, no front matter).
- `document`: `Source`, `SourceRange`, `Edit` and `DocumentSnapshot` (parse, edit, append, blocks); an edit that is not in the text and on character boundaries is an `EditError`.
- `inline`: `InlineContent` for titles and labels: the body's inline rules, block syntax as written (D2).
- `anchor`: `Anchor` (with affinity) and `Annotations` (author and version ids) that follow edits.
- `math`: RaTeX (the household's one pin) to SVG with its size and baseline, and `FormulaCache<T>`, the byte-bounded cache holding whatever the app makes of a formula (Terminal keeps an iced handle in it).
- `highlight`: Terminal's highlighter (aliases, file names, first-line clues, the token cache and limits), classes from `household-highlight`.

The tests include the differential test in both dialects (`CEREA_FUZZ=<n>` runs more scripts), an append test (streaming), and Terminal's formula tests on the analysis.

### household-wait

This is the `ui_wait` draft's core, without its widgets and without libcosmic's `Task`: `start`/`start_blocking` return an `Events<T>` stream. The kinds follow where the work happens, with the defaults set on 16 Oct:

| Kind | Deadline |
|---|---|
| `Local` (this machine or the LAN) | 2 s |
| `Remote` (ssh, the internet) | 10 s |
| `Long` | none; stalled after 15 s without progress, and cancellable by default |
| `Person` | none |

Tiers: `Instant` (≤ 100 ms, nothing shown), `Spinner` from 100 ms, `Bar` from 1 s. The messages are `TOO_LONG` ("This took too long and was stopped. Try again.") and `STILL_WAITING` ("Still waiting. Nothing has changed for 15 seconds."). Cancellation is tokio-util's `CancellationToken`. Keyed waits replace the old one (latest wins); `.join()` is opt-in. The tests run on tokio's paused clock, apart from the one that kills a real child process.

### household-type

"Paper mode" means the conversations' Paper view, and Cerea's Text view is to look like the conversations' Text view (16 Oct). One crate holds both, as two `Style`s: `household_type::paper()` and `household_type::text()`. It is called `household-type`, not `household-paper`, because it holds the Text view too. The values are cosmic-term's (origin/main f79a869e), from `ThreadStyle::with_paper` (`src/thread/view.rs`) and `build_block`, `gap_before` and `CellSpec::new` (`src/thread/rich.rs`).

| | Paper | Text |
|---|---|---|
| Text | Libertinus Serif, 20 px, 1.5, justified | the interface's sans-serif, 16 px, 1.5, ragged |
| Measure | 48 em | 52 em |
| Headings 1–6 | 1.55 / 1.32 / 1.16 / 1.05 / 1 / 1 of the text, bold; lines 1.2 / 1.3 / 1.35 / 1.4 / 1.4 / 1.4 | the same |
| Between blocks | 0.7 em; 0.25 em between the first blocks of two items of one list, at any depth (a new list at the same depth or further out takes 0.7 em); 0.5 em more above a heading | the same |
| Code block | Noto Sans Mono at 0.88 × 0.86 of the text (15.1 px), lines 1.5 of its size | 0.88 (14.1 px) |
| Inline code | 0.92 × 0.86 (15.8 px), the text's line | 0.92 (14.7 px) |
| Formulas | 1.1 of the text; display centred, unnumbered | the same |
| Lists | 1.5 em a level; marks right-aligned 0.45 em before the text, in the one faded tone (muted); • then ◦; items justified | ragged |
| Quotation | 1.1 em a level; a 3 px bar at its left edge; the body's soft tone, justified | ragged |
| Code, maths, tables, figures | 0.5 em padding all round (the terminal's plate) | the same |
| Tables | centred; cells 0.4 em; bold head row at the rows' size, in the darkest; 1.5 px rule under it, 1 px between rows, none under the last | the same |
| Links | bold | bold |

The size and line spacing are the shared settings (`paper-size`, `paper-line-spacing`, `prose-size`, `prose-line-spacing`); `Style::size` and `Style::line` are their defaults. Everything else is in ems of the size. The colours are not here: `Ink` names the tone (text, strong, muted, rule) and each app takes it from `household-tones`.

**The drift test.** `reference::SAMPLE` is a Markdown page with headings 1–4, paragraphs, inline code, bold, italic, inline maths, a link, a bullet list with a nested item, a numbered list, a quotation, a code block, a table and display maths. `reference::PAPER` and `reference::TEXT` hold where the terminal sets each line (left edge, baseline, width, size), each bullet and number, the quotation's bar, the table's rules and the formula's box, at 20 px in 960 px and at 16 px in 832 px. An app lays the sample out in its own view and calls `reference::compare`. Anything more than half a pixel out fails. Cerea does this in `src/paper_match_tests.rs`, the terminal in `src/thread/rich/type_drift.rs`.

**Changing the typography.** Change `paper()` or `text()`, then the terminal. Measure the terminal again with its drift test: `CT_TYPE_REFERENCE=<dir> cargo test type_drift` in cosmic-term writes `<dir>/measured.rs` for `src/reference/measured.rs` here (the probe in `crates/household-type/probe/` is the same code, kept for reference). Then update Cerea. Both apps' tests fail until all three agree.

**What the comparison with Cerea found in the terminal, and how it was settled (16 Oct, cosmic-term "Terminal UI batch 4").**

- Footnotes are parsed: a reference is its label raised, a note a list item numbered by its label.
- The Text view follows the shared `prose-line-spacing`.
- A nested list's first item, and the next outer item after it, take the tight gap (0.25 em), not 0.7 em. A new list at the same depth or further out still takes 0.7 em.
- A quotation's text is in the body's soft tone, not muted (rules 25d, 25e: long reading).
- A table's bold head row is in the darkest, as bold is everywhere.
- List marks are in the one faded tone (`MUTED_ALPHA`).
- Code (blocks and inline) is in the body's soft tone, as the body is.
- Rule 25f: the terminal now sets code, display maths and tables on the page with a border instead of a plate (16 Oct); the padding is unchanged, so lines are where they were.

## Checks

Run `scripts/preflight` before pushing (`neo-dev scripts/preflight` on Neo).
It checks formatting and runs both Clippy jobs with warnings denied.
Rustup and CI read the Rust version and components from
[`rust-toolchain.toml`](rust-toolchain.toml). The crates' `rust-version`
fields describe the minimum version for consumers.

The widgets need libcosmic's system libraries and the COSMIC icon theme for
pixel tests. See the [CI workflow](.github/workflows/ci.yml) for the setup
on Ubuntu. To run the test suites from the workspace root, use

```sh
cargo test --workspace --exclude household-widgets --locked
cargo test -p household-widgets --locked
cargo test -p household-widgets --all-features --locked
```

CI runs `scripts/preflight base` and the first test command in the `check`
job. The `widgets` job runs `scripts/preflight widgets` and the two widget
test commands. Pull requests from forks run on GitHub-hosted runners with
a read-only token. Neither job needs secrets.

## No panic paths

These are applications that people use, and a panic takes the whole window away from them. So the code an app runs has no path that panics but one that is listed here with its reason and shown, by a type or a test, to be out of reach. A number, a tree or a state it cannot use is a value of the types (an `Option`, an error, a case), and it goes on.

A mistake in a program is not hidden for that. What can happen in a program without mistakes (a file, the network, what a person types) is an error, returned and handled. What only a mistake can cause is made impossible with types where that is reasonable, and is otherwise a `debug_assert!`, which stops a build in development. It is never turned into an error, a default or a result that nobody reads. Tests may panic, since a panic there is a failing test.

Eight Clippy lints hold it, denied at the head of every crate's `lib.rs`, the same in each: `unwrap_used`, `expect_used`, `panic`, `unreachable`, `todo`, `unimplemented`, `indexing_slicing` and `string_slice`. They cannot be said once for the workspace in `Cargo.toml`: Clippy's settings that leave tests out do not cover `unreachable`, `todo` or `string_slice`, nor a helper function in `tests/`. **A new crate copies the attribute**, and `household-widgets/tests/lints.rs` fails while a crate is without it, or has another list or another condition.

- **What holds them** is Clippy on the library built without `cfg(test)`. `--all-targets` includes that build, so CI's two Clippy commands do.
- **A new file is held from its first line**, except one below a module that has an exception; and new code in an old file is held too, except in an item or a module that has one.
- **Code that does not pass yet says so where it stands**, with an `expect` naming only the lints it fails and, as its reason, what cures it: the stage of the work, or the type, that will give its data the shape it lacks. It stands at the items that fail, where they can be named one by one; it stands at the module only where the failing sites run through most of it, so that naming them would name the module. A module inside an excepted one that passes denies the lints again at its own `mod` line, since the outer exception covers it too.
- **Every exception is in one list**, `EXCEPTED` in `household-widgets/tests/lints.rs`: the module or item, its lints and what cures it. The test reads the sources of every crate and fails if one of the lints is allowed, expected or set to warn anywhere that the list does not say, or if an exception in the list is gone. The list only shrinks: once the code passes, its `expect` is itself an error. Do not add to it.
- **What nothing holds**, and whoever changes the code has to look for: a new site of an excepted lint inside the module or item that has the exception; a lint allowed by a name it had before (Clippy's own warning of the old name is an error in CI only); an `allow` in what a macro from outside the workspace expands to, a derive's included, which is in no source the test reads.
- **A wrapper's hook takes its content's tree through `InChild`** (`household-widgets/src/forward.rs`), never as `tree.children[0]`: that a missing tree means nothing to do is said there once. A `diff` written by hand makes a missing one anew, with `diff_in` of the same file.
- **What the lints do not see**, and a reader must: `assert!`, a `RefCell` borrowed twice, arithmetic that overflows, `clamp` with its ends crossed, `Vec::insert` and `remove`, a range given to `VecDeque::drain`, adding to an `Instant`, `Duration::mul_f32` and its like, a division of integers, a tree's state downcast (`tree.state.downcast_ref`) where the tree was made for a widget of another kind.

**Known and open.** What an app can do today that panics, and that no lint sees. An entry goes when its stage comes; "debug" is a `debug_assert!`, which a release build leaves out.

| Where (`household-widgets`, unless named) | What an app does | Stage |
|---|---|---|
| `scroll_list.rs`, `leading` and `items` | adds a leading child after the items, or two runs of items (debug) | the list's redesign |
| `tabs.rs`, `Model::new`, `select` and `strip` | gives no tabs, selects one past the last, or gives a least viewport that is negative or not finite | the tab strip's rebuild |
| `tab_strip.rs`, `close_control`; `new` | gives a width that is not finite and above 0; gives tabs that are not the model's, in its order (debug) | the tab strip's rebuild |
| `layout_alike.rs`, `Alike::in_holder` | shows a view in which two parts of one holder have one name (debug): a release build knows neither by it | none: that a development build stops is what is wanted |
| `window.rs`, `mount` and `queue` | provides panels with no chain open, puts a trigger outside every window root or under a root of another type (debug) | the menus' rebuild as attached surfaces |
| `household-settings`, `Store::get` and `source` | asks for a name that is no shared key (debug) | none yet |
| `household-wait`, `Debounce::poke` and `Coalesce::push` | waits for a time within a millisecond of the last the clock can tell | the wait crate's own fix, with what becomes of a wait's processes |

## Licence

The kit is GPL-3.0-only (`LICENSE`). Each crate's `Cargo.toml` names its licence: `household-tones` is `GPL-3.0-only AND AGPL-3.0-only`, because its APCA port keeps apca-w3's AGPL notice; `household-widgets` is GPL-3.0-only.

## Open questions

- **APCA's table and the household's text.** Black on white reaches Lc 106.
  - 12 px at weights 400–700 is for spot text only.
  - 14 px regular asks Lc 100 as content and Lc 85 as sub-fluent text. Darkest on light (Lc 91.0) passes as sub-fluent only.
  - 16 px regular prose asks Lc 90: darkest passes on light (91.0) but not on lightish (79.5).
  - Paper's 20 px body text asks Lc 86.7 (71.7 + 15), and dark gives 75.3 on light.
  - A heading above 24 px may not exceed Lc 90, and darkest on light gives 91.0.
  - The body rule (+15 below Lc 75) jumps: a cell of Lc 70 asks 85, one of 75 asks 75. That is in apca-w3's README and ARC's Gold level as written.
  - The table's reference font is Barlow (x-height 0.506); Noto Sans's is 0.536 and Libertinus's 0.429.
  - Rule 25c's flat levels (75/60/45/30) are gone, so these pairs need a decision before the apps' CI uses `passes`.
- **Rule 25d's own claim.** It says reading text reaches Lc 75 in either arrangement. Dark (#525252) on lightish (#d7d7d7), arrangement B's page, gives Lc 63.8. In dark mode, #d0d0d0 on #272727 gives Lc −74.8.
- **The code palette.** On lightish the light colours give Lc 56–60. On dark plates Keyword, Function, Number and Tag give Lc 44–56.
- **Long work.** It has no total deadline and is flagged at 15 s without progress, not stopped. Should a stall also stop it after a while?
- **The arrangement setting.** "Page: Light | Lightish" is a shared setting in rule 25d, but it is not yet a key in `household-settings`.
- **Non-text levels.** `on_muted` still chooses by the WCAG 2 ratio. APCA's table gives only Lc 15 as the floor for non-text; rule 25c's Lc 45 for icons is the household's own level.
