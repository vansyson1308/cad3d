#!/usr/bin/env python3
"""Solves the mechanism of a package once more, from its STEP files and assembly.json alone, with
another kernel and another solver, and holds where the tool then goes to the way that was asked for.

    python3 -I apps/cad3d-mcp/scenario/path_check.py PACKAGE.zip DUE.json [REPORT.json]
            [--turn PART DEGREES]

DUE.json is the task, written by whoever runs this and not read off the package: {"rows": [[angle,
[x, y, z], kind], ...], "may": {xyMax, xyRms, zMax, zDrawing, xyLifting, closing, clear},
"others"?: [{"probe": ID, "eccentric": {"throw": e, "reach": R + r}, "from": [x, y, z], "along":
[x, y, z]}]}. Another probe that a round disc drives is held to where an eccentric puts it, e cos a +
sqrt(reach^2 - e^2 sin^2 a) from the shaft: nobody asked for a way of it, so this is of no target.

Open CASCADE (see step_check.py for how to have it) reads the solids. The outline of a cam is cut out of
its solid at the height that assembly.json gives, and the radius of a roller is measured on its own
round face. All joints together are then a system of equations for where every part stands, solved by
Newton's method; no part is taken to go any special way, and nothing is read of samples.csv before the
way is there. --turn turns one part about its own Z axis before that, as if it had been made so: that
has to be found out. It ends with 0 where all agrees, 1 where something does not, and 2 where a part of
it was not checked.
"""

import csv
import io
import json
import math
import random
import sys
import tempfile
import time
import traceback
import zipfile
from pathlib import Path

try:
    import numpy as np
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve, BRepAdaptor_Surface
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeVertex, BRepBuilderAPI_Transform
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepExtrema import BRepExtrema_DistShapeShape
    from OCP.GeomAbs import GeomAbs_Circle, GeomAbs_Cylinder, GeomAbs_Line
    from OCP.gp import gp_Ax1, gp_Dir, gp_Pln, gp_Pnt, gp_Trsf
    from OCP.IFSelect import IFSelect_RetDone
    from OCP.STEPControl import STEPControl_Reader
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_SOLID
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
except ImportError as e:
    print(f"Nothing was checked: {e}")
    sys.exit(2)

# What two kernels and two solvers may differ by, mm.
SAME = 1e-5
checks, figures = [], {}


def check(what, ok, told=None):
    checks.append({"what": what, "ok": bool(ok), **({} if told is None else {"told": told})})
    if not ok:
        print(f"  NOT SO: {what}: {told}")
    return bool(ok)


def every(shape, kind, cast):
    out, e = [], TopExp_Explorer(shape, kind)
    while e.More():
        out.append(cast(e.Current()))
        e.Next()
    return out


def solids_of(data, folder):
    path = Path(folder) / "one.step"
    path.write_bytes(data)
    r = STEPControl_Reader()
    if r.ReadFile(str(path)) != IFSelect_RetDone:
        raise ValueError("it is no STEP file")
    r.TransferRoots()
    return every(r.OneShape(), TopAbs_SOLID, TopoDS.Solid)


def turned(shape, degrees):
    t = gp_Trsf()
    t.SetRotation(gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), math.radians(degrees))
    return TopoDS.Solid(BRepBuilderAPI_Transform(shape, t, True).Shape())


xyz = lambda p: np.array([p.X(), p.Y(), p.Z()])


# The outline of a cam, in the plane of the side of the joint: its origin, x and axis x x.


class Outline:
    """Lines and arcs, each from where it begins to where it ends."""

    def __init__(self, lines, arcs):
        self.a = np.array([l[0] for l in lines]).reshape(-1, 2)
        self.d = np.array([np.subtract(l[1], l[0]) for l in lines]).reshape(-1, 2)
        self.c = np.array([a[0] for a in arcs]).reshape(-1, 2)
        self.r, self.start, self.sweep = (np.array([a[k] for a in arcs]) for k in (1, 2, 3))
        ends = lambda t: self.c + self.r[:, None] * np.stack([np.cos(t), np.sin(t)], 1)
        self.ends = [ends(self.start), ends(self.start + self.sweep)] if len(arcs) else []

    def off(self, p):
        """How far `p` is from it."""
        out = []
        if len(self.a):
            t = np.clip(((p - self.a) * self.d).sum(1) / (self.d**2).sum(1), 0, 1)
            out.append(np.hypot(*(self.a + t[:, None] * self.d - p).T).min())
        if len(self.r):
            v = p - self.c
            t = np.mod(np.arctan2(v[:, 1], v[:, 0]) - self.start, 2 * math.pi)
            on = np.abs(np.hypot(*v.T) - self.r)
            ends = np.minimum(*(np.hypot(*(e - p).T) for e in self.ends))
            out.append(np.where(t <= self.sweep, on, ends).min())
        return min(out)

    def points(self, each=6):
        s = np.linspace(0, 1, each)
        lines = [a + t * d for a, d in zip(self.a, self.d) for t in s]
        arcs = [c + r * np.array([math.cos(b + t * w), math.sin(b + t * w)]) for c, r, b, w in zip(self.c, self.r, self.start, self.sweep) for t in s]
        return np.array(lines + arcs)

    def length(self):
        return np.hypot(*self.d.T).sum() + (self.r * self.sweep).sum()


def arc(centre, r, start, sweep):
    """One that goes the way angles go up."""
    return (centre, r, start + min(sweep, 0), abs(sweep))


def outline(solid, side):
    """The outermost loop of the solid at the height of `side`."""
    o, n, x = (np.array(side[k], float) for k in ("origin", "axis", "x"))
    y = np.cross(n, x)
    flat = lambda p: np.array([(p - o) @ x, (p - o) @ y])
    cut = BRepAlgoAPI_Section(solid, gp_Pln(gp_Pnt(*o), gp_Dir(*n)))
    pieces = []
    for e in every(cut.Shape(), TopAbs_EDGE, TopoDS.Edge):
        c = BRepAdaptor_Curve(e)
        a, b = c.FirstParameter(), c.LastParameter()
        p, q = flat(xyz(c.Value(a))), flat(xyz(c.Value(b)))
        if c.GetType() == GeomAbs_Line:
            pieces.append((p, q, None))
        elif c.GetType() == GeomAbs_Circle:
            k = c.Circle()
            centre, up = flat(xyz(k.Location())), xyz(k.Axis().Direction()) @ n
            v = p - centre
            pieces.append((p, q, arc(centre, k.Radius(), math.atan2(v[1], v[0]), math.copysign(b - a, up))))
        else:
            raise ValueError(f"an edge of the cut is neither line nor circle: {c.GetType()}")
    loops = []
    while pieces:
        loop = [pieces.pop()]
        end = loop[0][1]
        while pieces and np.hypot(*(end - loop[0][0])) > 1e-6:
            k, back = min(((k, b) for k in range(len(pieces)) for b in (0, 1)), key=lambda t: np.hypot(*(pieces[t[0]][t[1]] - end)))
            if np.hypot(*(pieces[k][back] - end)) > 1e-6:
                raise ValueError("the outline is not closed")
            one = pieces.pop(k)
            loop.append(one)
            end = one[1 - back]
        loops.append(loop)
    far = lambda loop: max(np.hypot(*p) for one in loop for p in one[:2])
    best = max(loops, key=far)
    return Outline([(p, q) for p, q, c in best if c is None], [c for *_, c in best if c is not None])


def drawing(text):
    """The one closed line of a DXF file: its corners, and the bulge of the way to the next."""
    lines = [l.strip() for l in text.splitlines()]
    pairs = list(zip(map(int, lines[::2]), lines[1::2], strict=True))
    unit = next((v[1] for k, v in enumerate(pairs[1:]) if pairs[k] == (9, "$INSUNITS")), None)
    check("a drawing is in millimetres", unit == "4", unit)
    corners, now, closed = [], None, False
    for code, value in pairs:
        if code == 0:
            now = value
            if now == "VERTEX":
                corners.append({10: 0.0, 20: 0.0, 42: 0.0})
        elif now == "POLYLINE" and code == 70:
            closed = int(value) & 1 == 1
        elif now == "VERTEX" and code in (10, 20, 42):
            corners[-1][code] = float(value)
    check("a drawing is one closed line", closed and len(corners) > 1, len(corners))
    lines, arcs = [], []
    for a, b in zip(corners, corners[1:] + corners[:1]):
        p, q, bulge = np.array([a[10], a[20]]), np.array([b[10], b[20]]), a[42]
        if bulge == 0:
            lines.append((p, q))
            continue
        # The bulge is the tangent of a quarter of the arc's angle, above zero where it goes with them.
        sweep, chord = 4 * math.atan(bulge), q - p
        r = np.hypot(*chord) / (2 * math.sin(abs(sweep) / 2))
        middle = (p + q) / 2 + np.array([-chord[1], chord[0]]) * (1 - bulge**2) / (4 * bulge)
        v = p - middle
        arcs.append(arc(middle, r, math.atan2(v[1], v[0]), sweep))
    return Outline(lines, arcs)


def roller_radius(solid, side):
    """The round face about the axis of `side` that reaches over its origin, from outside."""
    o, n = np.array(side["origin"], float), np.array(side["axis"], float)
    found = set()
    for f in every(solid, TopAbs_FACE, TopoDS.Face):
        s = BRepAdaptor_Surface(f)
        if s.GetType() != GeomAbs_Cylinder:
            continue
        c = s.Cylinder()
        at, along = xyz(c.Axis().Location()), xyz(c.Axis().Direction())
        if np.linalg.norm(np.cross(along, n)) > 1e-9 or np.linalg.norm(np.cross(at - o, n)) > 1e-7:
            continue
        reach = sorted((xyz(s.Value(0, v)) - o) @ n for v in (s.FirstVParameter(), s.LastVParameter()))
        if reach[0] <= 1e-9 and reach[1] >= -1e-9:
            found.add(round(c.Radius(), 9))
    return max(found, default=None)


# Where everything stands. A body is a matrix and a place; what is fixed to each other goes as one.


def cross(a, b):
    return np.array([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]])


def spin(w):
    """The turn about `w` by its length: O. Rodrigues, 1840."""
    a = math.sqrt(w @ w)
    k = np.array([[0, -w[2], w[1]], [w[2], 0, -w[0]], [-w[1], w[0], 0]])
    if a < 1e-12:
        return np.eye(3) + k
    k = k / a
    return np.eye(3) + math.sin(a) * k + (1 - math.cos(a)) * k @ k


class Mechanism:
    def __init__(self, a, walls, radii):
        self.zero = {p["id"]: (np.array(p["rotation"]), np.array(p["origin"])) for p in a["parts"]}
        self.of = {k: k for k in self.zero}
        fixed = [j["between"] for j in a["joints"] if j["type"] == "fixed"] + [[a["ground"][0], g] for g in a["ground"][1:]]
        for x, y in fixed:
            old, new = self.of[y], self.of[x]
            self.of = {k: new if v == old else v for k, v in self.of.items()}
        self.ground = self.of[a["ground"][0]]
        self.free = sorted(set(self.of.values()) - {self.ground})
        self.joints = [j for j in a["joints"] if j["type"] != "fixed"]
        self.driver, self.walls, self.radii = a["driver"]["joint"], walls, radii
        # Of every body: how it stands in the one it goes with.
        self.within = {k: self.into(self.zero[v], self.zero[k]) for k, v in self.of.items()}
        self.start = {k: self.zero[k] for k in self.free}
        # Every side of a joint, in the axes of what its part goes with.
        self.sides = []
        for j in self.joints:
            own = {}
            for k, v in j["anchors"].items():
                r, t = self.within[v["on"]]
                own[k] = (self.of[v["on"]], np.array([r @ np.array(v[n], float) + (t if n == "origin" else 0) for n in ("origin", "axis", "x")]))
            self.sides.append(own)
        self.undo = None

    @staticmethod
    def into(frame, body):
        r, t = frame
        return r.T @ body[0], r.T @ (body[1] - t)

    def stands(self, state, body):
        r, t = state.get(self.of[body]) or self.zero[self.ground]
        q, s = self.within[body]
        return r @ q, r @ s + t

    def misses(self, state, j, sides, angle):
        """What is left of the equations of one joint: lengths in mm, and turns as sines."""
        at = {}
        for k, (body, own) in sides.items():
            r, t = state.get(body) or self.zero[self.ground]
            o, n, x = own @ r.T
            at[k] = (o + t, n, x)
        kind = j["type"]
        if kind in ("revolute", "prismatic"):
            (o, n, x), (p, m, u) = at["base"], at["moving"]
            y = cross(n, x)
            out = [m @ x, m @ y, (p - o) @ x, (p - o) @ y]
            if kind == "prismatic":
                return out + [u @ y]
            out.append((p - o) @ n)
            if j["id"] == self.driver:
                a = math.radians(angle)
                out.append(u @ (math.cos(a) * y - math.sin(a) * x))
            return out
        if kind == "pin_in_slot":
            (p, m, _), (o, _, x) = at["pin"], at["slot"]
            across = cross(m, x)
            return [(p - o) @ across / math.sqrt(across @ across)]
        if kind == "point_on_plane":
            (p, *_), (o, n, _) = at["point"], at["plane"]
            return [(p - o) @ n]
        if kind == "cam_roller":
            (o, n, x), (p, m, _) = at["cam"], at["roller"]
            p = p + m * ((o - p) @ n) / (m @ n)
            q = np.array([(p - o) @ x, (p - o) @ cross(n, x)])
            return [self.walls[j["id"]].off(q) - self.radii[j["id"]]]
        raise ValueError(f"no such joint is known here: {kind}")

    def all_misses(self, state, angle):
        return np.array([v for j, s in zip(self.joints, self.sides) for v in self.misses(state, j, s, angle)])

    def moved(self, state, by):
        return {k: (spin(by[6 * i : 6 * i + 3]) @ state[k][0], state[k][1] + by[6 * i + 3 : 6 * i + 6]) for i, k in enumerate(self.free)}

    def slopes(self, state, angle):
        n, h = 6 * len(self.free), 1e-6
        step = lambda i, s: self.all_misses(self.moved(state, np.eye(n)[i] * s), angle)
        return np.array([(step(i, h) - step(i, -h)) / (2 * h) for i in range(n)]).T

    def pose(self, angle, near):
        """Where all stands at `angle`, looked for from `near`."""
        state = near
        for k in range(40):
            left = self.all_misses(state, angle)
            if np.abs(left).max() < 1e-10:
                return state
            # The slopes hardly change from one angle to the next: they are taken anew where the last
            # ones do not bring it there soon.
            if self.undo is None or (k and k % 5 == 0):
                slopes = self.slopes(state, angle)
                if np.linalg.matrix_rank(slopes) < len(slopes[0]):
                    raise ValueError(f"{angle}: the joints leave something free")
                self.undo = np.linalg.pinv(slopes)
            state = self.moved(state, -self.undo @ left)
        raise ValueError(f"{angle}: no pose, {np.abs(self.all_misses(state, angle)).max()} is left")


# What is wanted, by hand: each coordinate goes from row to row by 10u^3 - 15u^4 + 6u^5.


def wanted(rows, angle):
    a = rows[0][0] + (angle - rows[0][0]) % 360
    k = next((k for k in range(1, len(rows)) if a < rows[k][0]), len(rows) - 1)
    (begin, p, *_), (to, q, kind) = rows[k - 1], rows[k]
    u = (a - begin) / (to - begin)
    s = 10 * u**3 - 15 * u**4 + 6 * u**5
    return kind, np.array(p) + s * np.subtract(q, p)


def main():
    argv = sys.argv[1:]
    turn, rest = {}, []
    while argv:
        one = argv.pop(0)
        if one == "--turn":
            name = argv.pop(0)
            turn[name] = float(argv.pop(0))
        else:
            rest.append(one)
    zf = zipfile.ZipFile(rest[0])
    due = json.loads(Path(rest[1]).read_text(encoding="utf-8"))
    rows, may = due["rows"], due["may"]
    a = json.loads(zf.read("assembly.json"))
    began = time.perf_counter()

    # Every part: one sound solid.
    solids, volume = {}, {}
    with tempfile.TemporaryDirectory() as folder:
        for p in a["parts"]:
            if p["part"] not in solids:
                found = solids_of(zf.read(p["file"]), folder)
                check(f"{p['file']} holds one sound solid", len(found) == 1 and BRepCheck_Analyzer(found[0]).IsValid(), len(found))
                solids[p["part"]] = turned(found[0], turn[p["part"]]) if p["part"] in turn else found[0]
        manifest = json.loads(zf.read("manifest.json"))
        poses = {p["file"]: solids_of(zf.read(p["file"]), folder) for p in manifest["poses"]}
    check("what is to be turned is there", set(turn) <= set(solids), sorted(turn))
    part = {p["id"]: p["part"] for p in a["parts"]}

    # The walls, by the solids; the drawings are the same walls.
    walls, radii = {}, {}
    for c in a["cams"]:
        j = next(j for j in a["joints"] if j["id"] == c["joint"])
        cam, roller = j["anchors"]["cam"], j["anchors"]["roller"]
        wall = walls[c["joint"]] = outline(solids[part[cam["on"]]], cam)
        radii[c["joint"]] = roller_radius(solids[part[roller["on"]]], roller)
        check(f"{c['roller']}: the radius of its round face", radii[c["joint"]] is not None and abs(radii[c["joint"]] - c["rollerRadius"]) < 1e-9, radii[c["joint"]])
        drawn = drawing(zf.read(c["drawing"]).decode("ascii"))
        apart = max([wall.off(p) for p in drawn.points()] + [drawn.off(p) for p in wall.points()])
        figures.setdefault("drawings", {})[c["drawing"]] = {"apartMm": apart, "lengthMm": drawn.length()}
        check(f"{c['drawing']} is the wall of {c['cam']} 1:1", apart < 1e-6 and abs(drawn.length() - wall.length()) < 1e-5, apart)

    # The way, before anything is known of what is wanted or was told.
    m = Mechanism(a, walls, radii)
    tool = next(p for p in a["probes"] if p["id"] == a["tool"])
    grid = [k / 10 for k in range(3600)]
    ends = [r[0] + d for r in rows[1:] for d in (-1e-6, 0, 1e-6)]
    dice = random.Random(int(a["contentHash"][:8], 16))
    odd = [round(dice.uniform(0, 360), 6) for _ in range(120)]
    zero = a["zero"]["angle"]
    way, states, near = {}, {}, m.pose(zero, m.start)

    def reached(state, probe=tool):
        r, t = m.stands(state, probe["on"])
        q, s = m.stands(state, probe["in"])
        return q.T @ (r @ np.array(probe["point"], float) + t - s)

    for angle in sorted({*grid, *(e % 360 for e in ends), *odd}):
        near = m.pose(angle, near)
        way[angle], states[angle] = reached(near), near
    figures["solved"] = {"angles": len(way), "seconds": round(time.perf_counter() - began, 1), "freedoms": 6 * len(m.free), "equations": len(m.all_misses(near, 0))}
    # Once round it is where it was, and from anywhere it is the same.
    once = reached(m.pose(360.0, near))
    closing = float(np.linalg.norm(once - way[0.0]))
    jumps = max(float(np.linalg.norm(reached(m.pose(o, states[p])) - way[o])) for p, o in zip(odd[1:], odd) if abs(p - o) < 25)
    check("a pose does not depend on where it was looked for from", jumps < 1e-7, jumps)

    # Held to the task.
    most = {k: (0.0, None) for k in ("xyMax", "zMax", "zDrawing", "xyLifting")}
    least = (math.inf, None)
    square = 0.0
    for angle, p in way.items():
        kind, w = wanted(rows, angle)
        xy, z = float(np.hypot(*(p - w)[:2])), float(abs(p[2] - w[2]))
        told = {"xyMax": xy, "zMax": z}
        if kind == "draw":
            told["zDrawing"] = abs(float(p[2]))
        if kind in ("lift", "lower"):
            told["xyLifting"] = xy
        if kind == "travel":
            least = min(least, (float(p[2]), angle), key=lambda t: t[0])
        for k, v in told.items():
            if v > most[k][0]:
                most[k] = (v, angle)
    square = sum(float(((way[g] - wanted(rows, g)[1])[:2] ** 2).sum()) for g in grid)
    figures["way"] = {**{k: {"mm": v, "at": at} for k, (v, at) in most.items()}, "xyRms": math.sqrt(square / len(grid)), "closing": closing, "clear": {"mm": least[0], "at": least[1]}}
    for k, (v, at) in most.items():
        check(f"{k} within {may[k]} mm", v <= may[k], {"mm": v, "at": at})
    check(f"the root of the mean square within {may['xyRms']} mm", figures["way"]["xyRms"] <= may["xyRms"], figures["way"]["xyRms"])
    check(f"one turn on it is back within {may['closing']} mm", closing <= may["closing"], closing)
    check(f"no lower than {may['clear']} mm on the way across", least[0] >= may["clear"], least)

    # What else the shaft drives, held to its own formula.
    for o in due.get("others", []):
        probe = next(p for p in a["probes"] if p["id"] == o["probe"])
        e, long = o["eccentric"]["throw"], o["eccentric"]["reach"]
        off = (0.0, None)
        for angle, state in states.items():
            w = math.radians(angle)
            s = e * math.cos(w) + math.sqrt(long**2 - (e * math.sin(w)) ** 2)
            is_off = float(np.linalg.norm(reached(state, probe) - np.array(o["from"], float) - s * np.array(o["along"], float)))
            off = max(off, (is_off, angle), key=lambda t: t[0])
        figures.setdefault("others", {})[o["probe"]] = {"angles": len(states), "offMm": off[0], "at": off[1]}
        check(f"{o['probe']} is where its eccentric puts it", off[0] <= SAME, off)

    # Held to the table that came with it.
    apart = (0.0, None)
    table = list(csv.DictReader(io.StringIO(zf.read("samples.csv").decode("ascii"))))
    known = 0
    for r in table:
        angle = float(r["angle.deg"])
        p = way.get(angle)
        if p is not None and r["of"] == "grid":
            known += 1
            off = float(np.linalg.norm(p - [float(r[k]) for k in ("x.mm", "y.mm", "z.mm")]))
            apart = max(apart, (off, angle), key=lambda t: t[0])
    figures["samples"] = {"compared": known, "apartMm": apart[0], "at": apart[1]}
    check("samples.csv is where the tool goes by the solids", known == 3600 and apart[0] <= SAME, apart)

    # The poses that were written down, and the solids of cam and roller themselves.
    figures["poses"] = []
    for told in manifest["poses"]:
        name = told["file"]
        angle = told["angle"]
        there = m.pose(angle % 360, min(states.items(), key=lambda s: abs(s[0] - angle % 360))[1])
        check(f"{name} holds every part once", len(poses[name]) == len(a["parts"]), len(poses[name]))
        worst, touch = 0.0, 0.0
        # Each solid of the file is one of the parts where that stands: told apart by its middle.
        due_at = {}
        for p in a["parts"]:
            r, t = m.stands(there, p["id"])
            trsf = gp_Trsf()
            trsf.SetValues(*(float(v) for i in range(3) for v in (*r[i], t[i])))
            due_at[p["id"]] = TopoDS.Solid(BRepBuilderAPI_Transform(solids[p["part"]], trsf, True).Shape())
        corners = lambda s: np.array(sorted(tuple(np.round(xyz(BRep_Tool.Pnt_s(TopoDS.Vertex(v))), 9)) for v in vertices(s)))
        left = [corners(s) for s in poses[name]]
        for i, s in due_at.items():
            mine = corners(s)
            alike = [k for k, c in enumerate(left) if len(c) == len(mine)]
            off = lambda c: max(float(np.linalg.norm(c - p, axis=1).min()) for p in mine)
            best = min(alike, key=lambda k: off(left[k]), default=None)
            worst = max(worst, math.inf if best is None else off(left[best]))
            if best is not None:
                left.pop(best)
        for c in a["cams"]:
            d = BRepExtrema_DistShapeShape(due_at[c["cam"]], due_at[c["roller"]])
            touch = max(touch, d.Value())
        # What a fixed joint holds together carries the motion on only where the two solids meet.
        held = 0.0
        for j in (j for j in a["joints"] if j["type"] == "fixed"):
            held = max(held, BRepExtrema_DistShapeShape(*(due_at[k] for k in j["between"])).Value())
        figures["poses"].append({"file": name, "angle": angle, "cornersOffMm": worst, "rollersOffMm": touch, "heldApartMm": held})
        check(f"{name}: every corner is where the joints bring it", worst <= SAME, worst)
        check(f"{name}: every roller is on its cam", touch <= SAME, touch)
        check(f"{name}: what is held together touches", held <= SAME, held)
    tip = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, tool["point"]))).Vertex(), solids[part[tool["on"]]])
    check("the point that is watched is on the solid of the tool", tip.Value() < 1e-7, tip.Value())

    failed = sum(not c["ok"] for c in checks)
    figures["seconds"] = round(time.perf_counter() - began, 1)
    if len(rest) > 2:
        Path(rest[2]).write_text(json.dumps({"passed": len(checks) - failed, "failed": failed, "figures": figures, "checks": checks}, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(figures))
    print(f"{len(checks) - failed} of {len(checks)} as they should be")
    return 1 if failed else 0


def vertices(shape):
    from OCP.TopAbs import TopAbs_VERTEX

    return every(shape, TopAbs_VERTEX, lambda v: v)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception:
        # Python itself would end with 1, which is to say that something does not agree.
        traceback.print_exc()
        sys.exit(2)
