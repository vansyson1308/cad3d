#!/usr/bin/env python3
"""Reads the STEP files of a package, of a plate, LightDock or MORPH ONE, with another kernel and holds
them to its figures.

    python3.13 -m venv <folder>
    <folder>/bin/pip install --require-hashes --no-deps --only-binary :all: -r apps/cad3d-mcp/scenario/requirements.txt
    <folder>/bin/python -I apps/cad3d-mcp/scenario/step_check.py PACKAGE.zip [REPORT.json]

The other kernel is Open CASCADE, open source, through the wheel `cadquery-ocp`: a tool of whoever
checks, not a dependency of anything here. Nothing springrep says of a solid is taken for granted.
Three accounts of each part are laid side by side: what Open CASCADE measures on the STEP file, what
the closed forms below give from the figures the user typed, and what the package publishes. They
agree within a millionth of a millimetre and a billionth of a volume, which the manifest must name
too, or this ends with 1; without Open CASCADE it ends with 2, for a file that no second reader
opened has not been checked.

The base and the lid are the two parts to be made. The other four in the assembly are envelopes of
components, for reference: their sizes are as measured or as illustrative as `elements.json` says.
A plate's package holds one part, and the axis, bore, depth and name of each hole are read off its
faces.
A digit's holds a bar, the tray and all eight parts at one stand: every corner of every part is held to
where the figures and the angle put it, and its colour to the side it shows. That says nothing of any
other angle.
"""

import hashlib
import io
import json
import math
import sys
import tempfile
import zipfile
from importlib import metadata
from itertools import combinations
from pathlib import Path

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRep import BRep_Tool
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Common
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.BRepGProp import BRepGProp
    from OCP.GeomAbs import GeomAbs_Cylinder, GeomAbs_Plane
    from OCP.GProp import GProp_GProps
    from OCP.collections import Sequence_TCollection_AsciiString, Sequence_TDF_Label
    from OCP.gp import gp_Trsf, gp_Vec
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPCAFControl import STEPCAFControl_Reader
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TCollection import TCollection_ExtendedString
    from OCP.TDataStd import TDataStd_Name
    from OCP.TDF import TDF_Label
    from OCP.TDocStd import TDocStd_Document
    from OCP.Quantity import Quantity_Color
    from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED, TopAbs_SOLID, TopAbs_VERTEX
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopLoc import TopLoc_Location
    from OCP.TopoDS import TopoDS
    from OCP.XCAFDoc import XCAFDoc_ColorSurf, XCAFDoc_DocumentTool, XCAFDoc_ShapeTool
except ImportError as e:
    print(f"UNCHECKED: Open CASCADE is not here ({e}). See scenario/requirements.txt", file=sys.stderr)
    sys.exit(2)

ENVELOPES = ["board", "plug", "status_led", "light_sensor"]
# A length in mm, and a volume as a part of itself.
LENGTH, RELATIVE = 1e-6, 1e-9

checks = []


def check(what, ok, told=None):
    checks.append({"what": what, "ok": bool(ok), **({} if told is None else {"told": told})})
    if not ok:
        print(f"  NOT SO: {what}: {told}")


def close(what, got, want, within):
    pairs = list(zip(got, want)) if isinstance(want, (list, tuple)) else [(got, want)]
    off = max(abs(a - b) for a, b in pairs)
    check(what, off <= within, {"got": got, "want": want, "off": off, "within": within})


def bounds(said):
    """What two accounts may differ by. A package that names other bounds would let more through by them,
    so the ones above hold whatever it says."""
    named = said["lengthToleranceMm"], said["volumeToleranceRelative"]
    check("the package names the bounds held to here", named == (LENGTH, RELATIVE), named)
    return LENGTH, RELATIVE


# By hand, from the figures alone.


def rounded(width, depth, corner):
    return width * depth - (4 - math.pi) * corner**2


def by_hand(s):
    """Volume and room of every element where it stands, in closed form."""
    sh, lid, mount, hole, board, plug = (s[k] for k in ("shell", "lid", "mount", "opening", "board", "plug"))
    w, d, h, wall, floor = (sh[k] for k in ("width", "depth", "height", "wall", "floor"))
    outer = rounded(w, d, sh["corner"])

    def within(by):
        return rounded(w - 2 * by, d - 2 * by, max(0.0, sh["corner"] - by))

    foot = floor + mount["standoff"]
    posts = 4 * math.pi * (mount["post"] / 2) ** 2 * mount["standoff"]
    base = outer * h - within(wall) * (h - floor) - wall * hole["width"] * hole["height"] + posts
    lip = wall + lid["gap"]
    holes = math.pi * ((lid["ledWindow"] / 2) ** 2 + (lid["sensorHole"] / 2) ** 2)
    cover = (outer - holes) * lid["thickness"] + (within(lip) - within(lip + lid["lipWidth"])) * lid["lipDepth"]
    x, y, top = mount["x"], mount["y"], foot + board["height"]
    end = x + board["length"] / 2
    out = {
        "base": (base, [-w / 2, -d / 2, 0], [w / 2, d / 2, h]),
        "lid": (cover, [-w / 2, -d / 2, h - lid["lipDepth"]], [w / 2, d / 2, h + lid["thickness"]]),
        "board": (
            board["length"] * board["width"] * board["height"],
            [x - board["length"] / 2, y - board["width"] / 2, foot],
            [end, y + board["width"] / 2, top],
        ),
        "plug": (
            plug["reach"] * plug["width"] * plug["height"],
            [end, y + plug["y"] - plug["width"] / 2, foot + plug["z"] - plug["height"] / 2],
            [end + plug["reach"], y + plug["y"] + plug["width"] / 2, foot + plug["z"] + plug["height"] / 2],
        ),
    }
    for name, one in (("status_led", s["led"]), ("light_sensor", s["sensor"])):
        r, cx, cy = one["diameter"] / 2, x + one["x"], y + one["y"]
        out[name] = (math.pi * r * r * one["height"], [cx - r, cy - r, top], [cx + r, cy + r, top + one["height"]])
    return out


def holes_by_hand(s):
    """Each hole of a plate by name, its middle and its radius, from pitches and quarter turns."""
    out = {}
    for name in "ab":
        c = s[name]
        for corner, sx, sy in (("NE", 1, 1), ("NW", -1, 1), ("SW", -1, -1), ("SE", 1, -1)):
            x, y = sx * c["pitchX"] / 2, sy * c["pitchY"] / 2
            for _ in range(c["rotation"] // 90):
                x, y = -y, x
            out[f"{name.upper()}.{corner}"] = (c["centerX"] + x, c["centerY"] + y, c["diameter"] / 2)
    return out


BARS = "abcdefg"
PINS = ["PD2", "PD3", "PD4", "PD5", "PD6", "PD7", "PB0"]


def digit_by_hand(s, stand):
    """Every part of a digit where it stands: its corners, its volume and, of a bar, how it lies."""
    bar, tray = s["bar"], s["tray"]
    l, w, t = bar["length"] / 2, bar["width"] / 2, bar["thickness"] / 2
    pitch = 2 * (l + bar["gap"])
    middles = [(0, 1), (0.5, 0.5), (0.5, -0.5), (0, -1), (-0.5, -0.5), (-0.5, 0.5), (0, 0)]
    outline = [(-l, 0), (w - l, -w), (l - w, -w), (l, 0), (l - w, w), (w - l, w)]
    out = {}
    for k, name in enumerate(BARS):
        was, on = (stand["before"] >> k) & 1, (stand["mask"] >> k) & 1
        # From one side to the other and back the way it came.
        angle = 180 * (1 - on) if was == on else abs(180 * (1 - was) - stand["turnDegrees"])
        sin, cos = math.sin(math.radians(angle)), math.cos(math.radians(angle))
        # Along the bar, across it, and out of its light side.
        along, light = ([1, 0, 0], [0, -sin, cos]) if name in "adg" else ([0, 1, 0], [sin, 0, cos])
        across = [light[1] * along[2] - light[2] * along[1], light[2] * along[0] - light[0] * along[2], light[0] * along[1] - light[1] * along[0]]
        origin = [middles[k][0] * pitch, middles[k][1] * pitch, 0]
        out[name] = {
            "corners": [[o + u * p + v * q + z * r for o, p, q, r in zip(origin, along, across, light)] for u, v in outline for z in (-t, t)],
            "volume": 2 * t * (2 * w * 2 * (l - w) + 2 * w * w),
            "faces": 8,
            "origin": origin,
            "ways": [along, across, light],
            "angle": angle,
            "on": bool(on),
            "side": "light" if angle < 90 else "dark" if angle > 90 else "edge",
        }
    inner = [pitch / 2 + w + tray["side"], pitch + w + tray["side"]]
    outer = [v + tray["wall"] for v in inner]
    levels = (outer, (-tray["depth"] - tray["floor"], t)), (inner, (-tray["depth"], t))
    out["tray"] = {
        "corners": [[a * x, b * y, z] for (x, y), heights in levels for a in (-1, 1) for b in (-1, 1) for z in heights],
        "volume": 4 * outer[0] * outer[1] * (t + tray["depth"] + tray["floor"]) - 4 * inner[0] * inner[1] * (t + tray["depth"]),
        "faces": 11,
        "origin": [0, 0, 0],
        "ways": [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
    }
    return out


# By Open CASCADE, from the files alone.


def count(shape, kind):
    n, e = 0, TopExp_Explorer(shape, kind)
    while e.More():
        n += 1
        e.Next()
    return n


def bores(shape, called=lambda face: None):
    """The round faces of a shape that look inwards: the middle, the radius, the two ends and the name of
    each. And how many faces are neither flat nor such."""
    found, other, e = [], 0, TopExp_Explorer(shape, TopAbs_FACE)
    while e.More():
        face = TopoDS.Face(e.Current())
        on = BRepAdaptor_Surface(face)
        if on.GetType() == GeomAbs_Cylinder:
            c = on.Cylinder()
            # A face looks away from the axis unless it is reversed or its axes are left-handed.
            inward = (face.Orientation() == TopAbs_REVERSED) == c.Direct()
            at, way = c.Location(), c.Axis().Direction()
            ends = sorted(at.Z() + v * way.Z() for v in (on.FirstVParameter(), on.LastVParameter()))
            round_ = on.LastUParameter() - on.FirstUParameter()
            found.append({"x": at.X(), "y": at.Y(), "r": c.Radius(), "ends": ends, "upright": abs(way.Z()), "inward": inward, "round": round_, "name": called(face)})
        elif on.GetType() != GeomAbs_Plane:
            other += 1
        e.Next()
    return found, other


def corners(shape):
    """Every corner of a shape, each once."""
    out, e = [], TopExp_Explorer(shape, TopAbs_VERTEX)
    while e.More():
        p = list(BRep_Tool.Pnt_s(TopoDS.Vertex(e.Current())).Coord())
        if all(math.dist(p, q) > 1e-7 for q in out):
            out.append(p)
        e.Next()
    return out


def volume(shape):
    p = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, p, 1e-12, False, False)
    return p.Mass()


def room(shape):
    """The box of the exact surfaces, with nothing added for tolerance."""
    b = Bnd_Box()
    b.SetGap(0.0)
    BRepBndLib.AddOptimal_s(shape, b, False, False)
    return list(b.CornerMin().Coord()), list(b.CornerMax().Coord())


def read_part(path):
    return read_named(path)[0]


def read_named(path):
    """The shape in a file, and what the file calls a face of it."""
    r = STEPControl_Reader()
    status = r.ReadFile(str(path))
    check(f"{path.name} is read", status == IFSelect_RetDone, str(status))
    lengths, angles, solid = (Sequence_TCollection_AsciiString() for _ in range(3))
    r.FileUnits(lengths, angles, solid)
    units = [lengths.Value(i + 1).ToCString() for i in range(lengths.Length())]
    check(f"{path.name} is in millimetres", set(units) == {"millimetre"}, units)
    r.TransferRoots()

    def called(face):
        # Asked of the reader itself, for what it read is gone with it, and of the face as it was read,
        # before the shape was put in its place.
        read = r.WS().TransferReader().EntityFromShapeResult(face.Located(TopLoc_Location()), 1)
        return read.Name().ToCString() if read else None

    return r.OneShape(), called


def read_assembly(path):
    """Each part of the assembly by name: its shape where it stands, the way it was put there, and its
    colour as red, green and blue."""
    doc = TDocStd_Document(TCollection_ExtendedString("checked"))
    r = STEPCAFControl_Reader()
    r.SetNameMode(True)
    r.SetColorMode(True)
    check(f"{path.name} is read", r.ReadFile(str(path)) == IFSelect_RetDone)
    r.Transfer(doc)
    tool = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
    paint = XCAFDoc_DocumentTool.ColorTool_s(doc.Main())
    free = Sequence_TDF_Label()
    tool.GetFreeShapes(free)
    check(f"{path.name} holds one assembly", free.Length() == 1 and XCAFDoc_ShapeTool.IsAssembly_s(free.Value(1)))
    parts, within = {}, Sequence_TDF_Label()
    XCAFDoc_ShapeTool.GetComponents_s(free.Value(1), within, False)
    for i in range(within.Length()):
        label, of = within.Value(i + 1), TDF_Label()
        XCAFDoc_ShapeTool.GetReferredShape_s(label, of)
        name = TDataStd_Name()
        of.FindAttribute(TDataStd_Name.GetID_s(), name)
        t = XCAFDoc_ShapeTool.GetLocation_s(label).Transformation()
        name, _, note = name.Get().ToExtString().partition(" (")
        c = Quantity_Color()
        has = paint.GetColor(XCAFDoc_ShapeTool.GetShape_s(of), XCAFDoc_ColorSurf, c)
        parts[name] = {
            "note": note.rstrip(")"),
            "shape": XCAFDoc_ShapeTool.GetShape_s(label),
            "origin": list(t.TranslationPart().Coord()),
            "turned": max(abs(t.Value(r + 1, c + 1) - (r == c)) for r in range(3) for c in range(3)),
            "ways": [[t.Value(row + 1, way + 1) for row in range(3)] for way in range(3)],
            "colour": [c.Red(), c.Green(), c.Blue()] if has else None,
        }
    return parts


def common(a, b):
    """The volume two shapes share."""
    op = BRepAlgoAPI_Common(a, b)
    if not op.IsDone():
        raise RuntimeError("Open CASCADE found no common part, nor that there is none")
    return volume(op.Shape())


def gap(a, b):
    d = BRepExtrema_DistShapeShape(a, b)
    if not d.IsDone():
        raise RuntimeError("Open CASCADE measured no distance")
    return d.Value()


def pushed(shape, x, y=0):
    t = gp_Trsf()
    t.SetTranslation(gp_Vec(x, y, 0))
    return BRepBuilderAPI_Transform(shape, t, True).Shape()


def dock(z, manifest):
    elements, review = (json.loads(z.read(f"{n}.json")) for n in ("elements", "review"))
    spec = json.loads(z.read("project.json"))["spec"]
    length, relative = bounds(manifest)
    told = {e["id"]: e for e in elements["elements"]}
    hand = by_hand(spec)
    measured = {}
    step = {f["holds"]: f["path"] for f in manifest["files"] if f["holds"]}
    check("STEP files: the two parts to be made, and the assembly", sorted(step) == ["assembly", "base", "lid"])
    check("made: base and lid; the rest are envelopes", {k: e["role"] for k, e in told.items()} == {"base": "made", "lid": "made"} | dict.fromkeys(ENVELOPES, "envelope"))

    def held(where, name, shape, moved):
        """One solid, sound, with the volume and the box that the figures and the package say."""
        want, lo, hi = hand[name]
        say = told[name]["measures"]
        check(f"{where}: one solid, sound", count(shape, TopAbs_SOLID) == 1 and BRepCheck_Analyzer(shape).IsValid())
        check(f"{where}: faces", count(shape, TopAbs_FACE) == say["faces"], [count(shape, TopAbs_FACE), say["faces"]])
        v, (a, b) = volume(shape), room(shape)
        close(f"{where}: volume by hand", v, want, relative * want)
        close(f"{where}: volume published", v, say["volumeMm3"], relative * want)
        close(f"{where}: box by hand", a + b, [p - q for p, q in zip(lo, moved)] + [p - q for p, q in zip(hi, moved)], length)
        close(f"{where}: box published", a + b, [p - q for p, q in zip(say["bboxMin"], moved)] + [p - q for p, q in zip(say["bboxMax"], moved)], length)
        measured[where] = {"volumeMm3": v, "byHandMm3": want, "publishedMm3": say["volumeMm3"], "min": a, "max": b}

    with tempfile.TemporaryDirectory() as dir:
        paths = {}
        for holds, name in step.items():
            paths[holds] = Path(dir, f"{holds}.step")
            paths[holds].write_bytes(z.read(name))
        # A part's own file has it at its own origin; the assembly says where that goes.
        for name in ("base", "lid"):
            held(f"{name}.step", name, read_part(paths[name]), told[name]["origin"])
        parts = read_assembly(paths["assembly"])
        read_part(paths["assembly"])
    check("the assembly has the six elements by name", set(parts) == set(hand), sorted(parts))
    for name, p in parts.items():
        # The STEP file itself says which are envelopes, and of what nobody has measured.
        e = told[name]
        want = "" if e["role"] == "made" else "envelope" if e["size"] == "measured" else "illustrative envelope, not measured"
        check(f"assembly, {name}: called what it is", p["note"] == want, p["note"])
        close(f"assembly, {name}: origin", p["origin"], told[name]["origin"], length)
        check(f"assembly, {name}: not turned", p["turned"] <= 1e-12, p["turned"])
        held(f"assembly, {name}", name, p["shape"], [0, 0, 0])

    pairs = {frozenset((p["a"], p["b"])): p for p in review["pairs"]}
    between = []
    for a, b in combinations(hand, 2):
        say = pairs[frozenset((a, b))]
        g, v = gap(parts[a]["shape"], parts[b]["shape"]), common(parts[a]["shape"], parts[b]["shape"])
        close(f"{a} and {b}: gap", g, say["gapMm"], length)
        check(f"{a} and {b}: share nothing", abs(v) <= 1e-6, v)
        between.append({"a": a, "b": b, "gapMm": g, "publishedMm": say["gapMm"], "commonMm3": v})

    # That this would see a clash: the board pushed into the right wall, whose opening it overlaps.
    sh, board, hole, mount = (spec[k] for k in ("shell", "board", "opening", "mount"))
    push = sh["width"] / 2 - sh["wall"] / 2 - hand["board"][2][0]
    lo, hi = hand["board"][1][2], hand["board"][2][2]
    high = max(0.0, min(hi, hole["z"] + hole["height"] / 2) - max(lo, hole["z"] - hole["height"] / 2))
    wide = max(0.0, min(mount["y"] + board["width"] / 2, hole["y"] + hole["width"] / 2) - max(mount["y"] - board["width"] / 2, hole["y"] - hole["width"] / 2))
    want = sh["wall"] / 2 * (board["width"] * board["height"] - wide * high)
    got = common(parts["base"]["shape"], pushed(parts["board"]["shape"], push))
    close(f"the board pushed {push:g} mm to the right cuts half through the wall", got, want, 1e-6)

    return {
        "contentHash": manifest["contentHash"],
        "within": {"lengthMm": length, "volumeRelative": relative},
        "measured": measured,
        "pairs": between,
        "pushed": {"byMm": push, "commonMm3": got, "byHandMm3": want},
        "sizes": {k: e["size"] for k, e in told.items()},
    }


def digit(z, manifest):
    spec, stand = json.loads(z.read("project.json"))["spec"], manifest["stand"]
    length, relative = bounds(manifest)
    hand, told = digit_by_hand(spec, stand), {e["id"]: e for e in manifest["elements"]}
    step = {f["holds"]: f["path"] for f in manifest["files"] if f["holds"]}
    check("STEP files: a bar, the tray and the assembly", sorted(step) == ["assembly", "bar", "tray"])
    check("it calls itself a model for reference", manifest["label"] == "Mô hình hình học tham khảo", manifest["label"])
    check("the manifest is in millimetres and degrees", (manifest["unit"], manifest["angleUnit"]) == ("mm", "degree"))
    check("the manifest names the seven bars and the tray", list(told) == [*BARS, "tray"], list(told))
    measured = {}

    def held(where, want, shape, at):
        """One solid, sound, with every corner where the figures put it."""
        check(f"{where}: one solid, sound", count(shape, TopAbs_SOLID) == 1 and BRepCheck_Analyzer(shape).IsValid())
        check(f"{where}: flat faces", bores(shape) == ([], 0) and count(shape, TopAbs_FACE) == want["faces"], count(shape, TopAbs_FACE))
        v, found = volume(shape), corners(shape)
        close(f"{where}: volume by hand", v, want["volume"], relative * want["volume"])
        off = max((min(math.dist(p, q) for q in found) for p in at), default=math.inf)
        check(f"{where}: {len(at)} corners, each where it should be", len(found) == len(at) and off <= length, {"corners": len(found), "off": off})
        measured[where] = {"volumeMm3": v, "byHandMm3": want["volume"], "corners": len(found), "cornersOffMm": off}

    with tempfile.TemporaryDirectory() as dir:
        paths = {}
        for holds, name in step.items():
            paths[holds] = Path(dir, f"{holds}.step")
            paths[holds].write_bytes(z.read(name))
        alone = {name: read_part(paths[name]) for name in ("bar", "tray")}
        read_part(paths["assembly"])
        parts = read_assembly(paths["assembly"])
    # A bar lies in its own file as g does in a digit at rest: about the origin, its light side up.
    held("bar.step", hand["g"], alone["bar"], digit_by_hand(spec, {"mask": 127, "before": 127, "turnDegrees": 180})["g"]["corners"])
    held("tray.step", hand["tray"], alone["tray"], hand["tray"]["corners"])
    check("the assembly has the eight parts by name", set(parts) == set(hand), sorted(parts))
    for k, (name, want) in enumerate(hand.items()):
        p, say = parts[name], told[name]
        held(f"assembly, {name}", want, p["shape"], want["corners"])
        close(f"assembly, {name}: origin", p["origin"], want["origin"], length)
        close(f"assembly, {name}: the way it lies", sum(p["ways"], []), sum(want["ways"], []), 1e-12)
        close(f"manifest, {name}: origin", say["origin"], want["origin"], length)
        close(f"manifest, {name}: rotation", [say["rotation"][r][c] for c in range(3) for r in range(3)], sum(want["ways"], []), 1e-12)
        if name == "tray":
            continue
        close(f"manifest, {name}: angle", say["angleDegrees"], want["angle"], 1e-9)
        check(f"manifest, {name}: bit, pin, state, side", (say["bit"], say["pin"], say["on"], say["sideToReader"]) == (k, PINS[k], want["on"], want["side"]), say)
        degrees, _, side = p["note"].partition(" deg, ")
        try:
            named = abs(float(degrees) - want["angle"]) <= 1e-9
        except ValueError:
            named = False
        check(f"assembly, {name}: called what it is", named and side == ("on edge" if want["side"] == "edge" else f"{want['side']} side out"), p["note"])
        # Amber is far more red than blue; the dark side and one seen on its edge are not.
        c = p["colour"]
        check(f"assembly, {name}: coloured as the side it shows", c is not None and (c[0] > 2 * c[2]) == (want["side"] == "light"), c)

    between = []
    for a, b in combinations(hand, 2):
        g, v = gap(parts[a]["shape"], parts[b]["shape"]), common(parts[a]["shape"], parts[b]["shape"])
        check(f"{a} and {b}: apart, and share nothing", g > 0 and abs(v) <= 1e-6, {"gapMm": g, "commonMm3": v})
        between.append({"a": a, "b": b, "gapMm": g, "commonMm3": v})
    say = next(c for c in manifest["checks"] if c["kind"] == "stand")
    check("the manifest says the same of this stand", (say["pairs"], say["sharedMm3"], say["holds"]) == (len(between), 0, True), say)
    if all(hand[b]["angle"] in (0, 180) for b in BARS):
        # The slanted ends of two neighbours at a corner lie side by side, a gap along each axis apart.
        for a, b in ("ab", "af", "bg", "cd", "cg", "de", "eg", "fg"):
            one = next(x["gapMm"] for x in between if {x["a"], x["b"]} == {a, b})
            close(f"{a} and {b} at rest: gap by hand", one, spec["bar"]["gap"] * math.sqrt(2), length)

    # That this would see a clash: a bar lying as a does, pushed half through the wall above it.
    bar, tray = spec["bar"], spec["tray"]
    deep = min(tray["wall"], bar["width"]) / 2
    push = hand["a"]["origin"][1] + tray["side"] + deep
    want = bar["thickness"] * ((bar["length"] - bar["width"]) * deep + deep**2)
    got = common(alone["tray"], pushed(alone["bar"], 0, push))
    close(f"a bar pushed {deep:g} mm into the wall above a", got, want, 1e-6)

    return {
        "contentHash": manifest["contentHash"],
        "stand": stand,
        "within": {"lengthMm": length, "volumeRelative": relative},
        "measured": measured,
        "pairs": between,
        "pushed": {"byMm": push, "commonMm3": got, "byHandMm3": want},
    }


def plate(z, manifest):
    project, told = json.loads(z.read("project.json")), manifest["step"]
    revision = next(r for r in project["revisions"] if r["id"] == manifest["revision"]["id"])
    spec, (length, relative) = revision["spec"], bounds(told)
    check("the revision is the one the manifest names", revision["contentHash"] == manifest["revision"]["contentHash"])
    check("millimetres in the project and the manifest", project["unit"] == manifest["unit"] == "mm", [project["unit"], manifest["unit"]])
    w, d, h = (spec["plate"][k] for k in ("width", "height", "thickness"))
    hand = holes_by_hand(spec)
    want = h * (w * d - sum(math.pi * r * r for _, _, r in hand.values()))
    step = [f["path"] for f in manifest["files"] if f["path"].endswith(".step")]
    check("one STEP file", len(step) == 1, step)
    with tempfile.TemporaryDirectory() as dir:
        path = Path(dir, "plate.step")
        path.write_bytes(z.read(step[0]))
        shape, called = read_named(path)
    check("one solid, sound", count(shape, TopAbs_SOLID) == 1 and BRepCheck_Analyzer(shape).IsValid())
    v, (a, b) = volume(shape), room(shape)
    close("volume by hand", v, want, relative * want)
    close("volume published", v, told["volumeMm3"], relative * want)
    close("volume published as expected", told["expectedVolumeMm3"], want, relative * want)
    check("one solid of eight holes published", (told["solids"], told["throughHoles"]) == (1, 8), [told["solids"], told["throughHoles"]])
    check("no deviation published past the bounds", 0 <= told["largestDeviationMm"] <= length, told["largestDeviationMm"])
    close("box by hand", a + b, [-w / 2, -d / 2, 0, w / 2, d / 2, h], length)
    close("box published", a + b, told["bboxMin"] + told["bboxMax"], length)
    found, other = bores(shape, called)
    check("six flat faces and a round one for each hole", other == 0 and len(found) == len(hand) and count(shape, TopAbs_FACE) == 6 + len(hand), [count(shape, TopAbs_FACE), len(found), other])
    rows = [line.split(",") for line in z.read("holes.csv").decode("utf-8-sig").splitlines()[1:]]
    listed = {r[0].strip('"'): [float(r[2]), float(r[3]), float(r[4]) / 2] for r in rows}
    check("holes.csv lists the same holes", sorted(listed) == sorted(hand), sorted(listed))
    said = {tuple(r[5:]) for r in rows}
    check("holes.csv says through and millimetres of each", said == {("through", "mm")}, sorted(said))
    measured = {}
    for name, (x, y, r) in hand.items():
        # The nearest is its own: no two holes of a plate that passed lie within a hair of each other.
        one = min(found, key=lambda f: math.hypot(f["x"] - x, f["y"] - y))
        close(f"{name}: middle and radius by hand", [one["x"], one["y"], one["r"]], [x, y, r], length)
        close(f"{name}: middle and radius in holes.csv", [one["x"], one["y"], one["r"]], listed.get(name, [math.inf] * 3), length)
        close(f"{name}: right through", one["ends"], [0, h], length)
        check(f"{name}: its wall is named for it", one["name"] == f"plate.{name}", one["name"])
        check(f"{name}: a hole, upright and all round", one["inward"] and abs(one["upright"] - 1) <= 1e-12 and abs(one["round"] - 2 * math.pi) <= 1e-9, one)
        measured[name] = one
    apart = {(p, q): math.hypot(hand[p][0] - hand[q][0], hand[p][1] - hand[q][1]) - hand[p][2] - hand[q][2] for p, q in combinations(hand, 2)}
    edge = {p: min(w / 2 - abs(x), d / 2 - abs(y)) - r for p, (x, y, r) in hand.items()}
    close("least between two holes, published", manifest["review"]["minHoleGap"]["value"], min(apart.values()), length)
    close("least from a hole to the edge, published", manifest["review"]["minEdgeGap"]["value"], min(edge.values()), length)
    return {
        "contentHash": manifest["revision"]["contentHash"],
        "within": {"lengthMm": length, "volumeRelative": relative},
        "measured": {"volumeMm3": v, "byHandMm3": want, "publishedMm3": told["volumeMm3"], "min": a, "max": b, "holes": measured},
    }


def main():
    data = Path(sys.argv[1]).read_bytes()
    z = zipfile.ZipFile(io.BytesIO(data))
    manifest = json.loads(z.read("manifest.json"))
    check("the archive holds the files of the manifest, once each", sorted(z.namelist()) == sorted(["manifest.json"] + [f["path"] for f in manifest["files"]]), z.namelist())
    for f in manifest["files"]:
        held = z.read(f["path"])
        check(f"{f['path']} is the file the manifest names", (hashlib.sha256(held).hexdigest(), len(held)) == (f["sha256"], f["bytes"]))
    seen = {"plate-studio/package": plate, "morph-one/package": digit}.get(manifest.get("format"), dock)(z, manifest)
    bad = [c["what"] for c in checks if not c["ok"]]
    report = {
        "status": "failed" if bad else "passed",
        "package": {"file": Path(sys.argv[1]).name, "sha256": hashlib.sha256(data).hexdigest(), "contentHash": seen.pop("contentHash")},
        "reader": {"kernel": "Open CASCADE", "cadquery-ocp": metadata.version("cadquery-ocp"), "python": sys.version.split()[0]},
        **seen,
        "checks": checks,
        "scope": "Nominal solids as written. Nothing here is a tolerance, a fit or a word on whether a part can be made.",
    }
    if len(sys.argv) > 2:
        Path(sys.argv[2]).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{len(checks) - len(bad)} of {len(checks)} hold, read by Open CASCADE (cadquery-ocp {metadata.version('cadquery-ocp')})")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
