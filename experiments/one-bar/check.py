#!/usr/bin/env python3
"""Holds what `one-bar try` wrote to a second kernel, Open CASCADE, and to figures worked out here.

    python3 -m venv <folder> && <folder>/bin/pip install cadquery-ocp==8.0.1.1.0
    <folder>/bin/python -I experiments/one-bar/check.py FOLDER

It opens the STEP file; measures its five solids and the gaps between them; draws the bar, its
neighbours and the tray again from the figures; turns them, and looks where the report says a turn
is free and where it says two parts meet. 0: all as it should be, 1: something is not, 2: not
checked. It says nothing of a real bar.
"""

import json
import math
import sys
from itertools import combinations
from pathlib import Path

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut
    from OCP.BRepBndLib import BRepBndLib
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_Transform
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.BRepGProp import BRepGProp
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakePrism
    from OCP.GProp import GProp_GProps
    from OCP.gp import gp_Pnt, gp_Trsf, gp_Vec
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer
except ImportError as e:
    print(f"UNCHECKED: Open CASCADE is not here ({e}). pip install cadquery-ocp==8.0.1.1.0", file=sys.stderr)
    sys.exit(2)

LENGTH, RELATIVE = 1e-6, 1e-9
bad = checks = 0


def check(what, ok, told=""):
    global bad, checks
    checks += 1
    bad += not ok
    if not ok:
        print(f"  NOT SO: {what}: {told}")


def volume(shape):
    p = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, p)
    return p.Mass()


def box(shape):
    b = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, b, False, False)
    lo, hi = b.CornerMin(), b.CornerMax()
    return [lo.X(), lo.Y(), lo.Z(), hi.X(), hi.Y(), hi.Z()]


def gap(a, b):
    return BRepExtrema_DistShapeShape(a, b).Value()


def shared(a, b):
    return volume(BRepAlgoAPI_Common(a, b).Shape())


def moved(shape, m):
    t = gp_Trsf()
    t.SetValues(*[v for row in m for v in row])
    return BRepBuilderAPI_Transform(shape, t, True).Shape()


def then(m, n):
    """m after n: both three rows of four."""
    at = lambda i, j: sum(m[i][k] * n[k][j] for k in range(3)) + (m[i][3] if j == 3 else 0)
    return [[at(i, j) for j in range(4)] for i in range(3)]


def back(m):
    r = [[m[j][i] for j in range(3)] for i in range(3)]
    return [r[i] + [-sum(r[i][k] * m[k][3] for k in range(3))] for i in range(3)]


def main(folder):
    b = json.loads((folder / "so-lieu.json").read_text(encoding="utf-8"))
    said = json.loads((folder / "ket-qua.json").read_text(encoding="utf-8"))
    bar, tray, m = b["digit"]["bar"], b["digit"]["tray"], b["mount"]
    length, width, thick, corner = (bar[k] for k in ("length", "width", "thickness", "gap"))
    journal, bore = m["shaft"] / 2, m["shaft"] / 2 + m["clearance"]
    half, near = bore + m["wall"], length / 2 + m["end"]
    far = near + m["bearing"]

    reader = STEPControl_Reader()
    if reader.ReadFile(str(folder / "mot-thanh.step")) != IFSelect_RetDone:
        print("UNCHECKED: the STEP file does not open", file=sys.stderr)
        return 2
    reader.TransferRoots()
    solids, walk = [], TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    while walk.More():
        solids.append(walk.Current())
        walk.Next()
    check("the file holds five solids", len(solids) == 5, len(solids))

    # The bar holds of the shaft what lies within it, which near a tip is less than the disc.
    cut = math.pi * journal**2 * (length - 2 * journal) + 2 * journal**3 * (math.pi - 4 / 3)
    piece = width * thick * (length - width / 2) + math.pi * journal**2 * 2 * far - cut
    below, above = ((2 * half * up - math.pi * bore**2 / 2) * m["bearing"] for up in (tray["depth"], half))
    due = {"piece": (piece, [-far, -width / 2, -thick / 2, far, width / 2, thick / 2])}
    for side, lo in (("left", -far), ("right", near)):
        hi = lo + m["bearing"]
        due[f"support {side}"] = (below, [lo, -half, -tray["depth"], hi, half, 0])
        due[f"cap {side}"] = (above, [lo, -half, 0, hi, half, half])
    found = {}
    for name, (v, room) in due.items():
        for s in solids:
            if max(abs(p - q) for p, q in zip(box(s), room)) < LENGTH:
                found[name] = s
                check(f"{name} is sound", BRepCheck_Analyzer(s).IsValid())
                check(f"{name} has its volume", abs(volume(s) / v - 1) < RELATIVE, (volume(s), v))
        check(f"{name} is where the figures put it", name in found)
    if len(found) == 5:
        for p, q in combinations(found, 2):
            check(f"{p} and {q} share nothing", shared(found[p], found[q]) < 1e-9)
        for side in ("left", "right"):
            for part in ("support", "cap"):
                g = gap(found["piece"], found[f"{part} {side}"])
                want = min(m["clearance"], m["end"])
                check(f"the {part} {side} stands off by the clearance", abs(g - want) < LENGTH, (g, want))
            check(f"the cap {side} lies on its support", gap(found[f"support {side}"], found[f"cap {side}"]) < 1e-7)

    # The same bar drawn again by this kernel, where the digit has it, and the tray round all seven.
    l, w = length / 2, width / 2
    outline = BRepBuilderAPI_MakePolygon()
    for x, y in ((-l, 0), (w - l, -w), (l - w, -w), (l, 0), (l - w, w), (w - l, w)):
        outline.Add(gp_Pnt(x, y, -thick / 2))
    outline.Close()
    flat = BRepBuilderAPI_MakeFace(outline.Wire()).Face()
    blank = BRepPrimAPI_MakePrism(flat, gp_Vec(0, 0, thick)).Shape()
    p = length + 2 * corner
    middles = dict(zip("abcdefg", ((0, p), (p / 2, p / 2), (p / 2, -p / 2), (0, -p), (-p / 2, -p / 2), (-p / 2, p / 2), (0, 0))))

    def place(k, degrees):
        s, c = math.sin(math.radians(degrees)), math.cos(math.radians(degrees))
        x, y = middles[k]
        if k in "adg":
            return [[1, 0, 0, x], [0, c, -s, y], [0, s, c, 0]]
        return [[0, -c, s, x], [1, 0, 0, y], [0, s, c, 0]]

    def round_box(x, y, lo, hi):
        return BRepPrimAPI_MakeBox(gp_Pnt(-x, -y, lo), gp_Pnt(x, y, hi)).Shape()

    x, y, rim = p / 2 + w + tray["side"], p + w + tray["side"], thick / 2
    outer = round_box(x + tray["wall"], y + tray["wall"], -tray["depth"] - tray["floor"], rim)
    frame = BRepAlgoAPI_Cut(outer, round_box(x, y, -tray["depth"], rim + 1)).Shape()
    own, turns = b["segment"], {"alike": (1, 1), "opposite": (1, -1), "first": (1, 0), "second": (0, 1)}
    here = back(place(own, 0))

    def stand(other, way, t):
        """The bar tried, and what it is tried against, in the frame of the bar at rest."""
        s, u = turns[way] if way else (1, 0)
        mine = moved(blank, then(here, place(own, s * t)))
        if other == "khung":
            return mine, moved(frame, here)
        if other in found:
            return mine, found[other]
        return mine, moved(blank, then(here, place(other[-1], u * t)))

    names = {"khung": "khung"}
    names |= {f"thanh {k}": f"thanh {k}" for k in "abcdefg"}
    for vn, en in (("trái", "left"), ("phải", "right")):
        names |= {f"gối {vn}": f"support {en}", f"nắp gối {vn}": f"cap {en}"}
    followed = 0
    for pair in said["pairs"]:
        if pair["phase"] != "turning" or pair["a"] != "thanh" or pair["b"] not in names:
            continue
        other = names[pair["b"]]
        ways = [(f.get("way"), f["through"]) for f in pair.get("followed", [])]
        for way, through in ways or [(None, {"is": "free"})]:
            followed += 1
            told = f"{pair['a']} / {pair['b']}, {way}: {through}"
            if through["is"] == "meet":
                free, met = through["freeToDegrees"], through["metAtDegrees"]
                for t in (free * k / 6 for k in range(7)):
                    check("free as far as said", shared(*stand(other, way, t)) < 1e-9, f"{told} at {t}")
                check("met a hair past where said", shared(*stand(other, way, met + 0.05)) > 1e-9, told)
            elif through["is"] in ("free", "close"):
                # Fifteen degrees apart, and off the angles springrep takes first.
                for t in (7.3 + 15 * k for k in range(12)):
                    g = gap(*stand(other, way, t))
                    check("no nearer than said", g >= pair["gapMm"] - LENGTH, f"{told} at {t}: {g}")
    print(f"{checks - bad} of {checks} as they should be, {followed} turns looked at again")
    return 1 if bad else 0


if __name__ == "__main__":
    for out in (sys.stdout, sys.stderr):
        # A console of Windows may have no letters for the names of the parts.
        out.reconfigure(encoding="utf-8")
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    sys.exit(main(Path(sys.argv[1])))
