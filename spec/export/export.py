#!/usr/bin/env python3
r"""The library's spec data as text, one file per page:   python3 export.py FILE.figcraft [--out DIR] [--previous DIR [--accept-gone]] [--all] [--keep-dump DIR]

    # page    View: Settings
    # source  sha256 of FILE
    # tool    figcraft-cli's version
    frame<TAB>path<TAB>stage<TAB>level<TAB>WxH<TAB>variant properties<TAB>facts<TAB>kind<TAB>layout<TAB>text
    part<TAB>path<TAB>x<TAB>y<TAB>w<TAB>h<TAB>kind<TAB>layout<TAB>text     one for each named node under the frame, in document order

A missing field is `-`. A path is the local names (`household.part`) of the named nodes from the frame's root down. A box is measured from the
frame's top left corner. Nothing invisible is written; a part beyond the edge of a scroller is written where it is drawn.

`text` is the characters of the visible text layers directly in the part: under it, also inside an unnamed instance, and not under another
named part (a text layer that is itself named is that part's text). They stand in document order, joined by ` ¶ `. Inside a text a backslash is
`\\`, a tab `\t`, a new line `\n` and a pilcrow `\p`. An empty text layer gives nothing.
A tag is not text: a layer whose name is `tag` or begins with `tag:` is skipped with all that is in it. Tags are the page's notes on the
drawing ("grows · scrolls ≥ one setting row"), not words of the design.

A part's stage: a part that is an instance of a component whose main carries a stage has `stage=N` among the words of its `layout`, sorted
with the others. N is what the main it shows says, as in the stage field of a `frame` line. So a row in a page says at which of its stages
it is drawn there. The word is the exporter's, not the library's. Any other part has no such word.

The page called `Prototypes` is left out: it is for trying things out and specifies nothing. It is known by that name alone. --all exports it
too. Without --all, a `prototypes.spec` in the folder of --previous is not compared.

What is a frame (spec.py, `Spec.frame`): a node that itself carries `household.stage` or `household.room`. One standing inside another, as a
panel in a window, has its parts written twice: under the outer frame with the composed path, and as a frame of its own, whose path is the
composed one. An instance inside a frame is a part, not a frame: its stage is the one its main says.

It stops, writing nothing, when a name is not a local name, a path is used twice in a frame, a part inside an instance has data that its main
does not carry, an instance says another stage than the main it shows, a frame inside a frame has no name, a value holds a character of
the format, or a text cannot be written (it is only `-`, or holds a control character). It stops too when two frames on a page are alike in
path, stage, level, room, variant properties and facts, for then nothing says which of them a test means: one of them needs a fact
(`household.frame`) that says what it shows. This does not hold for `Prototypes`. And it stops when a node's own `household.layout` has a
key `stage`, for that word is written here. With --previous it lists what differs from an earlier
export and ends with exit status 3 when a path is gone and --accept-gone is not given; the new export is then not written. A frame is known
there by its path, room, variant properties and facts (and, among frames alike in these, by their order): a change of its stage, level, kind,
sharing or text is a changed line in the diff, not another frame. The rules on parts inside instances, on an instance's stage and on a
`stage` in `household.layout` are checked in the whole file, also on a page that is not exported.

Faults of the data that do not stop it go to `faults.txt` beside the pages: every part that says `share=shrinks` and no `floor`.

--out is the folder `spec` beside this script. Where the script lies in a folder `spec/export`, as in the kit, --out and --previous are both the
folder above it.

The file is read through a dump of 77 MB that figcraft-cli writes to a temporary directory; the directory is gone when it has been read.
--keep-dump DIR writes it to DIR/dump-export.json instead, and leaves it there.
"""
import argparse
import collections
import hashlib
import json
import pathlib
import re
import subprocess
import sys
import tempfile
from spec import CLI, HERE, NAME, Spec, dump, flat, safe

KIT = HERE.parent if (HERE.parent.name, HERE.name) == ("spec", "export") else None
args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
args.add_argument("file")
args.add_argument("--out", default=KIT or HERE / "spec")
args.add_argument("--previous", default=KIT)
args.add_argument("--accept-gone", action="store_true")
args.add_argument("--all", action="store_true")
args.add_argument("--keep-dump", metavar="DIR")
args = args.parse_args()
sys.setrecursionlimit(10000)
wrong, faults = [], []
TRY_OUT = "Prototypes"


def number(x):
    return f"{round(x, 2) + 0:.2f}".rstrip("0").rstrip(".")


def file_name(page):
    return re.sub(r"[^a-z0-9]+", "-", page.lower()).strip("-") + ".spec"


def boxes(file, roots):
    """What FigCraft draws for each root: every node under it that shows, with its box on the page and a text's characters."""
    fields = ["absoluteBounds", "visible", "children", "characters"]
    steps = [{"command": "node.get", "params": {"id": i, "depth": 64, "fields": fields}} for i in roots]
    with tempfile.NamedTemporaryFile("w", suffix=".json") as script:
        json.dump(steps, script)
        script.flush()
        r = subprocess.run([CLI, "run", script.name, "--in", str(file)], capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stdout[-500:] + r.stderr[-1000:])
    return dict(zip(roots, (json.loads(line)["result"] for line in r.stdout.splitlines() if line.startswith("{"))))


def cells(*values):
    return "\t".join(v if v else "-" for v in values)


ESCAPES = {"\\": r"\\", "\t": r"\t", "\n": r"\n", "¶": r"\p"}


def text_of(top, s, where):
    """The text field of one part: what its own text layers say."""
    found = []

    def look(node):
        if node.get("visible") is False:
            return
        if node.get("characters"):
            found.append("".join(ESCAPES.get(c, c) for c in node["characters"]))
        for c in node.get("children") or []:
            if "part" not in s.data(c["id"]) and not re.match(r"tag(:|$)", s.name(c["id"]) or ""):
                look(c)

    look(top)
    text = " ¶ ".join(found)
    if text == "-" or re.search(r"[\x00-\x1f\x7f]", text):
        wrong.append(f"{where}: the text {text!r} cannot be written")
    return text


def write_frame(s, page, tree, before, lines, frames):
    """The frame drawn as `tree`, then the frames inside it. `before` is the path of what it stands in, `frames` what the
    frames of the page met so far are known by."""
    i, d, origin = tree["id"], s.data(tree["id"]), tree["absoluteBounds"]
    where, inside, seen = f"{page}, {s.name(i)!r} ({i})", [], {}
    own_path = "/".join(before + ([d["part"]] if "part" in d else []))
    if before and "part" not in d:
        wrong.append(f"{where}: a frame inside a frame, without a name")
    room = d["room"] if "room" in s.own[i] else f"{number(origin['width'])}x{number(origin['height'])}"
    if not re.fullmatch(r"[\d.]+x[\d.]+", room):
        wrong.append(f"{where}: the room {room!r} is not WxH")
    variant = ";".join(p.strip() for p in s.name(i).split(",")) if s.variant(i) else ""

    def no_floor(layout, path, node):
        if re.search(r"(^|;)share=shrinks(;|$)", layout) and not re.search(r"(^|;)floor=", layout):
            faults.append((page, f"{own_path or s.name(i)}, stage {d.get('stage', '-')}, {room}", path, node))

    layout = flat(d.get("layout"), where)
    if not before:                              # one inside another is a part of that already
        no_floor(layout, own_path or "-", i)
    known_by = (own_path, d.get("stage"), d.get("level") or "Preferred", room, variant, flat(d.get("frame"), where))
    if page != TRY_OUT and known_by in frames:
        wrong.append(f"{where}: nothing tells this frame from {frames[known_by]}: {' '.join(v or '-' for v in known_by)}")
    frames[known_by] = f"{s.name(i)!r} ({i})"
    lines.append(cells("frame", *known_by, d.get("kind"), layout, text_of(tree, s, where)))

    def part(node, path):
        if node.get("visible") is False:
            return
        n = node["id"]
        mine = s.data(n)
        if "part" in mine:
            if not NAME.fullmatch(mine["part"]):
                wrong.append(f"{where}: {mine['part']!r} on {s.name(n)!r} ({n}) is not a local name")
            path = path + [mine["part"]]
            if node is not tree:
                line, b = "/".join(path), node["absoluteBounds"]
                if line in seen:
                    wrong.append(f"{where}: two parts are called {line}: {seen[line]} and {n}")
                seen[line] = n
                said, main = mine.get("layout"), s.component(n)
                if main in s.N and "stage" in s.data(main):
                    said = json.dumps({**json.loads(said or "{}"), "stage": s.data(main)["stage"]})
                layout = flat(said, f"{where}, {line}")
                no_floor(layout, line, n)
                box = [number(v) for v in (b["x"] - origin["x"], b["y"] - origin["y"], b["width"], b["height"])]
                lines.append(cells("part", line, *box, mine.get("kind"), layout, text_of(node, s, f"{where}, {line}")))
        if node is not tree and s.frame(n, True):
            inside.append((node, path[:-1] if "part" in mine else path))
        if node.get("childCount") and not node.get("children"):
            wrong.append(f"{where}: deeper than 64 levels at {n}")
        for c in node.get("children") or []:
            part(c, path)

    part(tree, list(before))
    # Only frames directly in this one: theirs are written when they are
    nested = {id(node) for node, _ in inside}
    def under(node, top):
        return any(id(c) == id(top) or under(c, top) for c in node.get("children") or [])
    for node, path in inside:
        if not any(under(other, node) for other, _ in inside if id(other) in nested and other is not node):
            write_frame(s, page, node, path, lines, frames)


def read(folder):
    """An export, as {file: {frame: {path: box}}}. Frames alike in every field are told apart by their order."""
    pages = {}
    for f in sorted(pathlib.Path(folder).glob("*.spec")):
        frames, count = {}, collections.Counter()
        for line in f.read_text().split("\n"):
            what, *rest = line.split("\t")
            if what == "frame":
                path, _stage, _level, *known_by = rest[:6]
                key = " ".join([path, *known_by])
                count[key] += 1
                here = frames[key + (f" #{count[key]}" if count[key] > 1 else "")] = {}
            elif what == "part":
                here[rest[0]] = [float(v) for v in rest[1:5]]
        pages[f.name] = frames
    return pages


def compare(old, new):
    """Prints what differs; answers whether any path is gone."""
    gone = 0
    for page in sorted(set(old) | set(new)):
        a, b = old.get(page, {}), new.get(page, {})
        for frame in [f for f in a if f not in b] + list(b):
            was, now = a.get(frame), b.get(frame)
            lost = [p for p in was or {} if p not in (now or {})]
            more = [p for p in now or {} if p not in (was or {})]
            moved = [p for p in now or {} if p in (was or {}) and max(abs(x - y) for x, y in zip(was[p], now[p])) > 0.5]
            gone += len(lost) + (now is None)
            if now is None or was is None or lost or more or moved:
                print(f"{page}: {frame}" + (": the frame is GONE" if now is None else ": the frame is new" if was is None else ""))
                if now is not None and was is not None:
                    for word, paths in (("gone", lost), ("new", more)):
                        for p in paths:
                            print(f"    {word}  {p}")
                    for p in moved:
                        print(f"    moved  {p}: {' '.join(map(number, was[p]))} -> {' '.join(map(number, now[p]))}")
    return gone


file, out = safe(args.file), pathlib.Path(args.out).resolve()
sha = hashlib.sha256(file.read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as own_folder:
    s = Spec(dump(file, "export", args.keep_dump or own_folder))
tool = subprocess.run([CLI, "--version"], capture_output=True, text=True).stdout.strip()
for i, own in s.own.items():
    if own and s.inner(i):
        given = s.data(s.N[i]["source"])
        for k in own:
            if own[k] != given.get(k):
                wrong.append(f"{s.name(i)!r} ({i}): `{k}` is written on a part inside an instance, and its main does not carry it")
    if "stage" in json.loads(own.get("layout") or "{}"):
        wrong.append(f"{s.name(i)!r} ({i}): its `household.layout` has a key `stage`, the word this exporter writes")
    main = s.component(i)
    if main in s.N and "stage" in own and own["stage"] != s.data(main).get("stage", own["stage"]):
        wrong.append(f"{s.name(i)!r} ({i}): says stage {own['stage']}, and shows the main of stage {s.data(main)['stage']}")
roots = {}
for page, name in s.pages:
    if name == TRY_OUT and not args.all:
        continue
    todo = list(reversed(s.children(page)))
    while todo:
        i = todo.pop()
        if s.field(i, "visible") is False:
            continue
        if s.frame(i, False):
            roots.setdefault(name, []).append(i)
        else:
            todo.extend(reversed(s.children(i)))
drawn = boxes(file, [i for those in roots.values() for i in those])
texts = {}
for page, those in roots.items():
    lines = [f"# page\t{page}", f"# source\t{sha}", f"# tool\t{tool}"]
    frames = {}
    for i in those:
        write_frame(s, page, drawn[i], [], lines, frames)
    slug = file_name(page)
    if slug in texts:
        wrong.append(f"two pages would be written to {slug}")
    texts[slug] = "\n".join(lines) + "\n"
if wrong:
    sys.exit("\n".join(["Nothing is written:"] + wrong))
with tempfile.TemporaryDirectory() as fresh:
    for slug, text in texts.items():
        (pathlib.Path(fresh) / slug).write_text(text)
    now = read(fresh)
if args.previous:
    before = read(args.previous)
    if not args.all:
        before.pop(file_name(TRY_OUT), None)
    lost = compare(before, now)
    if lost and not args.accept_gone:
        print(f"{lost} gone. Nothing is written; give --accept-gone if that is meant.")
        sys.exit(3)
out.mkdir(parents=True, exist_ok=True)
for slug, text in texts.items():
    (out / slug).write_text(text)
lines, count = ["# Parts that say `share=shrinks` and no `floor`: page, frame, path, node"], collections.Counter(page for page, *_ in faults)
lines += [f"# {page}\t{count[page]}" for page in roots] + ["\t".join(map(str, fault)) for fault in faults]
(out / "faults.txt").write_text("\n".join(lines) + "\n")
for f in sorted(out.glob("*.spec")):
    if f.name == file_name(TRY_OUT) and not args.all:
        print(f"{f} is from an export with --all. Not written again, not removed.")
    elif f.name not in texts:
        print(f"{f} is from an earlier export: its page has no frames now. Not removed.")
for slug, frames in now.items():
    print(f"{slug}: {len(frames)} frames, {sum(map(len, frames.values()))} parts")
print(f"faults.txt: {len(faults)} parts say share=shrinks and no floor")
