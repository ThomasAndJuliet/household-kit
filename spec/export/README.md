# The specification, as text

The files in `spec/` say what the household's design draws. There is one for each page of the household's FigCraft library that draws a view (`view-*.spec`), and `composites.spec` for the composite components. The kit's tests and the applications' tests compare what the code lays out with these files (`household_widgets::spec`, behind the feature `spec`).

**The exporter in this folder writes them, and nobody else does.** A file is never corrected by hand: the library is changed and exported again, and the diff of the files is what a person reads.

## What a file holds

Tab-separated text. A missing field is `-`.

    # page    the page's name
    # source  sha256 of the library file that was read
    # tool    the version of figcraft-cli
    frame  path  stage  level  WxH  variant properties  facts  kind  layout  text
    part   path  x  y  w  h  kind  layout  text

A `frame` line is one drawn frame. The `part` lines after it are its named parts, in the order of the document. A path is the local names of the named parts from the frame's root down, joined by `/`. A box is measured from the frame's top left corner. `layout` holds the sharing words as `key=value;key=value`.

**A part's stage.** If a part is an instance of a component whose main carries a stage, its `layout` also holds `stage=N`, sorted with the other words. N is the stage of the main that is shown, as in the stage field of a `frame` line. So a `setting-row` inside a page frame says at which of its stages it is drawn there, and the kit can compare that with the stage the row chose. Any other part has no `stage` word. The exporter writes the word itself; it is not in the library. If a node's own `household.layout` has a key `stage`, the exporter names the node and writes nothing.

`text` holds the characters of the visible text layers that are directly in the part: under it, also inside an instance without a name, and not under another named part. They stand in document order, joined by ` ¶ ` (space, pilcrow, space). Inside a text:

| Written | Means |
|---|---|
| `\\` | a backslash |
| `\t` | a tab |
| `\n` | a new line |
| `\p` | a pilcrow |

**Tags are not text.** The pages carry small notes on the drawing, such as "grows · scrolls ≥ one setting row". A layer whose name is `tag` or begins with `tag:` is skipped with all that is in it. A note under any other name would be exported as words of the design.

**No two frames of a page are alike.** A test finds its frame by path, room, variant properties and facts. If two frames agree in path, stage, level, room, variant properties and facts, the exporter names both and writes nothing. One of them then needs a fact in the library (`household.frame`) that says what it shows, such as `state=idle` beside `state=working`. The page `Prototypes` is not held to this.

The head of `export.py` says the rest: what counts as a frame, and when the exporter stops and writes nothing.

## Running the exporter

It needs `figcraft-cli`, FigCraft's command line. `CLI` at the head of `spec.py` is the path it is run from: set it to where yours is. Give it a copy of the library: it refuses a file called `household.figcraft`.

    python3 export.py COPY.figcraft

| Option | |
|---|---|
| `--out DIR` | The folder to write to. In `spec/export/` the default is the folder above, `spec/`; anywhere else it is a folder `spec` beside the script. |
| `--previous DIR` | The export to compare with. In `spec/export/` the default is again `spec/`; anywhere else nothing is compared. |
| `--accept-gone` | Write although a path is gone. |
| `--all` | Export the page `Prototypes` too. It is for trying things out and specifies nothing, so it is left out otherwise; it is known by that name. Its file is not kept in `spec/`. |
| `--keep-dump DIR` | Keep the dump the library is read through (77 MB, `DIR/dump-export.json`), for debugging. Otherwise it goes to a temporary directory that the script removes. |

**A lost path stops it.** The parts of the code are named by these paths, so one that goes missing unnoticed is a part the tests no longer compare. The exporter lists the paths that are gone, new or moved. If any is gone it writes nothing and ends with exit status 3; `--accept-gone` says that the loss is meant. A changed word, kind or text is not listed: it shows in the diff of the files. A frame whose own path, room, properties or facts change is listed as gone and as new, with all its parts.

**`faults.txt`**, beside the pages, lists faults of the data that do not stop the export: named parts that say `share=shrinks` and give no `floor`, with a count for each page. They are mended in the library.
