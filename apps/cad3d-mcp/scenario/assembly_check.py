#!/usr/bin/env python3
"""Reads the STEP files of a package of declared parts with another kernel, and holds them to figures
that neither the model nor the package gave.

    <venv>/bin/python -I apps/cad3d-mcp/scenario/assembly_check.py PACKAGE.zip [DUE.json] [REPORT.json]

The other kernel is Open CASCADE, as in step_check.py, which says how to have it. What is measured here
is measured on the STEP files. It is held to what the manifest says and, with DUE.json, to what whoever
runs this worked out by hand:

    {"parts": {ID: {"volume": mm3, "box": [[x, y, z], [x, y, z]], "bores": [{"x", "y", "r", "from", "to"}]}},
     "placed": {NAME: {"part": ID, "origin": [x, y, z], "rotation": [[…], […], […]]}},
     "box": [[…], […]], "gaps": [{"a": NAME, "b": NAME, "gap": mm}]}

`bores` are all the round faces of a part that look inwards and stand upright, each once: a hole made
of two half faces is one. `volume` and `gap` are closed forms. Nothing in DUE.json may be read off the
package. It ends with 0 where all agree, 1 where something does not, and 2 where nothing was checked.
"""

import hashlib
import json
import math
import sys
import tempfile
import zipfile
from itertools import combinations
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import step_check as by  # noqa: E402  It ends with 2 where Open CASCADE is not there.

from OCP.BRepCheck import BRepCheck_Analyzer  # noqa: E402
from OCP.collections import Sequence_TDF_Label  # noqa: E402
from OCP.IFSelect import IFSelect_RetDone  # noqa: E402
from OCP.STEPCAFControl import STEPCAFControl_Reader  # noqa: E402
from OCP.TCollection import TCollection_AsciiString, TCollection_ExtendedString  # noqa: E402
from OCP.TDataStd import TDataStd_Name  # noqa: E402
from OCP.TDF import TDF_Label, TDF_Tool  # noqa: E402
from OCP.TDocStd import TDocStd_Document  # noqa: E402
from OCP.TopAbs import TopAbs_SOLID  # noqa: E402
from OCP.XCAFDoc import XCAFDoc_DocumentTool, XCAFDoc_ShapeTool  # noqa: E402

FORMAT = "cad3d-parametric/package"
# Of a file written with fifteen digits or more and read by another kernel: a length in mm, a volume
# as a part of itself, and an entry of a rotation, which times the 1000 mm of a model is a length.
LENGTH, RELATIVE, TURN = 1e-6, 1e-9, 1e-9
# Shared room that is no more than what a kernel makes of two faces that touch, mm³.
TOUCH = 1e-6

check, close = by.check, by.close


def named(label):
    n = TDataStd_Name()
    return n.Get().ToExtString() if label.FindAttribute(TDataStd_Name.GetID_s(), n) else None


def entry(label):
    text = TCollection_AsciiString()
    TDF_Tool.Entry_s(label, text)
    return text.ToCString()


def read_assembly(path):
    """Each usage of a part in the file by its name: the definition it is of, and where it stands."""
    doc = TDocStd_Document(TCollection_ExtendedString("checked"))
    r = STEPCAFControl_Reader()
    r.SetNameMode(True)
    check(f"{path.name} is read", r.ReadFile(str(path)) == IFSelect_RetDone)
    r.Transfer(doc)
    tool = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
    free, within = Sequence_TDF_Label(), Sequence_TDF_Label()
    tool.GetFreeShapes(free)
    one = free.Length() == 1 and XCAFDoc_ShapeTool.IsAssembly_s(free.Value(1))
    check(f"{path.name} is one assembly of products, not loose solids", one)
    out = {}
    if not one:
        return out
    XCAFDoc_ShapeTool.GetComponents_s(free.Value(1), within, False)
    for i in range(within.Length()):
        label, of = within.Value(i + 1), TDF_Label()
        XCAFDoc_ShapeTool.GetReferredShape_s(label, of)
        t = XCAFDoc_ShapeTool.GetLocation_s(label).Transformation()
        name = named(label)
        check(f"{name} is named once", name and name not in out, name)
        out[name] = {
            "part": named(of),
            "definition": entry(of),
            "shape": XCAFDoc_ShapeTool.GetShape_s(label),
            "own": XCAFDoc_ShapeTool.GetShape_s(of),
            "origin": [t.Value(row, 4) for row in (1, 2, 3)],
            "rotation": [[t.Value(row, way) for way in (1, 2, 3)] for row in (1, 2, 3)],
        }
    return out


def upright_bores(shape):
    """The holes of a part, each once: the faces round one axis at one radius are one hole."""
    found, _ = by.bores(shape)
    holes = []
    for f in found:
        if not f["inward"] or abs(f["upright"] - 1) > TURN:
            continue
        same = [h for h in holes if math.dist((h["x"], h["y"], h["r"]), (f["x"], f["y"], f["r"])) < LENGTH]
        if same:
            h = same[0]
            h["round"] += f["round"]
            h["from"], h["to"] = min(h["from"], f["ends"][0]), max(h["to"], f["ends"][1])
        else:
            holes.append({"x": f["x"], "y": f["y"], "r": f["r"], "from": f["ends"][0], "to": f["ends"][1], "round": f["round"]})
    return holes


def matched(what, got, due):
    """Each due hole against the nearest one found, none of them twice."""
    check(f"{what} has {len(due)} upright holes", len(got) == len(due), len(got))
    left = list(got)
    for k, d in enumerate(due):
        if not left:
            break
        near = min(left, key=lambda h: math.dist((h["x"], h["y"]), (d["x"], d["y"])))
        left.remove(near)
        close(f"{what}: hole {k + 1}", [near[f] for f in ("x", "y", "r", "from", "to")], [d[f] for f in ("x", "y", "r", "from", "to")], LENGTH)
        close(f"{what}: hole {k + 1} goes all the way round", near["round"], 2 * math.pi, 1e-9)


def main(argv):
    if not 1 <= len(argv) <= 3:
        print(__doc__, file=sys.stderr)
        return 2
    by.checks.clear()  # Of a package read before this one by the same process.
    package = Path(argv[0])
    due = json.loads(Path(argv[1]).read_text(encoding="utf-8")) if len(argv) > 1 else {}
    told = {"package": package.name, "sha256": hashlib.sha256(package.read_bytes()).hexdigest()}
    with tempfile.TemporaryDirectory() as folder, zipfile.ZipFile(package) as z:
        folder = Path(folder)
        names = z.namelist()
        plain = all(n == Path(n).name and "\\" not in n for n in names) and len(set(names)) == len(names)
        check("the names in the package are plain, and each is there once", plain, names)
        said = json.loads(z.read("manifest.json"))
        if said.get("format") != FORMAT:
            print(f"UNCHECKED: {package.name} is a {said.get('format')}, see step_check.py", file=sys.stderr)
            return 2
        for f in said["files"]:
            data = z.read(f["path"])
            check(f"{f['path']} is the file listed", hashlib.sha256(data).hexdigest() == f["sha256"])
            if f["path"].endswith(".step"):
                (folder / f["path"]).write_bytes(data)
        named_bounds = said["lengthToleranceMm"], said["volumeToleranceRelative"]
        check("the package names the bounds held to here", named_bounds == (LENGTH, RELATIVE), named_bounds)

        # The other kernel does not live through being asked for a file that is not there.
        due_files = {d["file"] for d in said["definitions"]} | {said["assembly"]["file"]}
        there = {f.name for f in folder.iterdir()}
        check("the STEP files are those of the parts and of the whole", there == due_files, sorted(there))
        if not due_files <= there:
            return 1
        parts = {}
        for d in said["definitions"]:
            shape = by.read_part(folder / d["file"])
            check(f"{d['id']} is one sound solid", by.count(shape, TopAbs_SOLID) == 1 and BRepCheck_Analyzer(shape).IsValid())
            v, box, m = by.volume(shape), by.room(shape), d["measures"]
            close(f"{d['id']}: volume as published", v, m["volumeMm3"], RELATIVE * abs(v))
            close(f"{d['id']}: box as published", box[0] + box[1], m["bboxMin"] + m["bboxMax"], LENGTH)
            parts[d["id"]] = {"volume": v, "box": box, "bores": upright_bores(shape)}
        placed = read_assembly(folder / said["assembly"]["file"])

    # The structure: a product for each part, a usage for each placed solid.
    listed = {o["id"]: o for o in said["occurrences"]}
    check("the usages are those of the manifest", set(placed) == set(listed), sorted(placed))
    definitions = {p["definition"] for p in placed.values()}
    check("each part is one product", len(definitions) == len(parts), len(definitions))
    for name, p in placed.items():
        same = {q["definition"] for q in placed.values() if q["part"] == p["part"]}
        check(f"{name}: all of {p['part']} share one product", len(same) == 1)
        o = listed.get(name)
        if o:
            check(f"{name} is of {o['part']}", p["part"] == o["part"], p["part"])
            close(f"{name}: origin as published", p["origin"], o["origin"], LENGTH)
            close(f"{name}: rotation as published", sum(p["rotation"], []), sum(o["rotation"], []), TURN)
        v = by.volume(p["own"])
        close(f"{name}: as much as its part's own file", v, parts[p["part"]]["volume"], RELATIVE * v)
    boxes = [by.room(p["shape"]) for p in placed.values()]
    whole = [[f(b[k][i] for b in boxes) for i in range(3)] for k, f in ((0, min), (1, max))] if boxes else [[0] * 3] * 2
    close("box of the whole as published", whole[0] + whole[1], said["assembly"]["bboxMin"] + said["assembly"]["bboxMax"], LENGTH)
    shared = {}
    for a, b in combinations(sorted(placed), 2):
        v = by.common(placed[a]["shape"], placed[b]["shape"])
        if v > TOUCH:
            shared[f"{a} & {b}"] = v
    check("no two solids share room", not shared, shared)

    # By hand, from outside.
    if "parts" in due:
        check("the parts are those due", set(parts) == set(due["parts"]), sorted(parts))
        for name, d in due["parts"].items():
            p = parts.get(name)
            if not p:
                continue
            close(f"{name}: volume by hand", p["volume"], d["volume"], RELATIVE * d["volume"])
            if "box" in d:
                close(f"{name}: box by hand", p["box"][0] + p["box"][1], d["box"][0] + d["box"][1], LENGTH)
            if "bores" in d:
                matched(f"{name} by hand", p["bores"], d["bores"])
    if "placed" in due:
        check("the placed solids are those due", set(placed) == set(due["placed"]), sorted(placed))
        for name, d in due["placed"].items():
            p = placed.get(name)
            if not p:
                continue
            check(f"{name} is of {d['part']} by hand", p["part"] == d["part"])
            close(f"{name}: origin by hand", p["origin"], d["origin"], LENGTH)
            if "rotation" in d:
                close(f"{name}: rotation by hand", sum(p["rotation"], []), sum(d["rotation"], []), TURN)
    if "box" in due:
        close("box of the whole by hand", whole[0] + whole[1], due["box"][0] + due["box"][1], LENGTH)
    for g in due.get("gaps", []):
        if g["a"] in placed and g["b"] in placed:
            close(f"gap from {g['a']} to {g['b']} by hand", by.gap(placed[g["a"]]["shape"], placed[g["b"]]["shape"]), g["gap"], LENGTH)

    wrong = [c for c in by.checks if not c["ok"]]
    told.update({
        "reader": f"Open CASCADE, cadquery-ocp {by.metadata.version('cadquery-ocp')}",
        "bounds": {"lengthMm": LENGTH, "volumeRelative": RELATIVE, "rotation": TURN, "touchingMm3": TOUCH},
        "definitions": len(definitions),
        "solids": len(placed),
        "parts": {k: {"volumeMm3": p["volume"], "box": p["box"], "uprightHoles": len(p["bores"]), "holes": p["bores"]} for k, p in parts.items()},
        "placed": {k: {f: p[f] for f in ("part", "origin", "rotation")} for k, p in placed.items()},
        "box": whole,
        "byHand": bool(due),
        "passed": len(by.checks) - len(wrong),
        "failed": len(wrong),
        "checks": by.checks,
    })
    if len(argv) > 2:
        Path(argv[2]).write_text(json.dumps(told, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{package.name}: {len(definitions)} products, {len(placed)} placed, {told['passed']} checks hold, {len(wrong)} do not")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
