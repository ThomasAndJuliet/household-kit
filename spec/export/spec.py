"""The library's spec data (`household.*`), read from the file's whole content as `figcraft-cli convert FILE out.json` writes it.
Shared by apply.py (which changes the data), export.py (which writes it out) and check.py.

Three kinds of node matter:
- a node of its own: a frame, a text, a component's main. Its data is what is written on it.
- an instance put somewhere by the page or by a main, also into another instance's slot (`source` is its main). What is written on it
  describes this use; the rest it takes from its main.
- a part inside an instance (`source` is the same part in the main). It takes everything from there, and should have nothing of its own.
FigCraft's own reading (`node.get` → pluginData) follows `source` only. For an instance inside an instance whose variant was changed it
therefore still answers with the old variant's data; here such an instance takes the data of the variant it shows.
"""
import json
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
CLI = str(pathlib.Path.home() / ".cache/figcraft-cli/figcraft-0.21.0/squashfs-root/usr/bin/figcraft-cli")
NAME = re.compile(r"[a-z0-9-]+")


def safe(path):
    path = pathlib.Path(path).resolve()
    if path.name == "household.figcraft":
        sys.exit("not on the library itself: give a copy")
    return path


def dump(path, tag, folder=HERE / "work"):
    path, out = safe(path), pathlib.Path(folder) / f"dump-{tag}.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([CLI, "convert", str(path), str(out)], check=True, capture_output=True)
    return json.loads(out.read_text())


class Spec:
    def __init__(self, document):
        self.doc = document
        self.N = {int(k): v for k, v in document["nodes"].items()}
        self.own = {i: {k[10:]: v for k, v in (n.get("plugin_data") or {}).items() if k.startswith("household.")} for i, n in self.N.items()}
        self.pages = [(p, self.N[p]["name"]) for p in document["pages"]]
        self.known = {}

    def component(self, i):
        """The main an instance shows, or None when the node is no instance."""
        n = self.N[i]
        if n.get("type") == "instance":
            return n.get("component")
        kind = n.get("kind")
        if isinstance(kind, dict) and kind.get("type") == "instance":
            return kind.get("component")
        return self.component(n["source"]) if n.get("source") in self.N and self.N[n["source"]].get("type") != "component" else None

    def inner(self, i):
        """Is it a part inside an instance (its source is the same part in the main, not a main itself)?"""
        source = self.N[i].get("source")
        return source in self.N and self.N[source].get("type") != "component"

    def use(self, i):
        """What is said where the instance was put: on it, or for an instance inside an instance on the same one in the main."""
        n = self.N[i]
        return {**(self.use(n["source"]) if self.inner(i) else {}), **self.own[i]}

    def data(self, i):
        if i not in self.known:
            n, main = self.N[i], self.component(i)
            if main in self.N:
                self.known[i] = {**self.data(main), **self.use(i)}
            else:
                self.known[i] = {**(self.data(n["source"]) if n.get("source") in self.N else {}), **self.own[i]}
        return self.known[i]

    def field(self, i, key):
        """A field as FigCraft shows it: the node's own, else its source's."""
        while key not in self.N[i] and self.N[i].get("source") in self.N:
            i = self.N[i]["source"]
        return self.N[i].get(key)

    def name(self, i):
        return self.field(i, "name")

    def children(self, i):
        return self.N[i].get("children", [])

    def variant(self, i):
        """A main in a set of variants: its properties."""
        parent = self.N[i].get("parent")
        return self.N[i].get("type") == "component" and self.N.get(parent, {}).get("type") == "componentSet"

    def frame(self, i, within):
        """Is this node a FRAME of the spec: something drawn in a stage or a room? An instance is one only where the stage is said at the
        use because its main says none (the tab strip); any other instance is a part of what it stands in, at the stage its main says."""
        if self.inner(i) or not ({"stage", "room", "window"} & set(self.own[i])):
            return False
        main = self.component(i)
        return main is None or (not within and "stage" not in self.data(main))


def flat(text, where):
    """`household.layout` or `household.frame` as key=value pairs joined by `;`, keys sorted."""
    def pairs(value, before=""):
        for k in sorted(value):
            v = value[k]
            if isinstance(v, dict):
                yield from pairs(v, before + k + ".")
            else:
                word = lambda x: json.dumps(x) if isinstance(x, (bool, int, float)) else str(x)
                yield before + k, ",".join(map(word, v)) if isinstance(v, list) else word(v)
    out = []
    for k, v in pairs(json.loads(text) if text else {}):
        if re.search(r"[;=\t\n]", k + v):
            sys.exit(f"{where}: `{k}` = `{v}` holds a character the format uses")
        out.append(f"{k}={v}")
    return ";".join(sorted(out)) or "-"
