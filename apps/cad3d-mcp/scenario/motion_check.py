#!/usr/bin/env python3
"""Holds a package of a motion to closed forms that neither the model nor the package gave, and with
another kernel to what its STEP files hold.

    python3 -I apps/cad3d-mcp/scenario/motion_check.py PACKAGE.zip DUE.json [REPORT.json] [--tables-only]

DUE.json is the task in figures, written by whoever runs this and not read off the package. One of

    {"kind": "two-slides", "RA": mm, "PA": deg, "RB": mm, "PB": deg}
    {"kind": "crank-rod-slide", "r": mm, "l": mm, "e": mm}
    {"kind": "post", "R": mm, "at": deg, "off": mm, "pin": mm, "post": mm, "height": mm}

What is due at each angle is worked out below. The tables need nothing but Python. The STEP files are
measured by Open CASCADE (see step_check.py for how to have it): where the round faces stand, not what
the package says of them; and the solids of the first file are turned and pushed by the closed forms
through angles of a seed, and the room between them is held to what the scan says it proved. It ends
with 0 where all agrees, 1 where something does not, and 2 where a part of it was not checked.
"""

import csv
import hashlib
import io
import json
import math
import random
import sys
import tempfile
import time
import zipfile
from itertools import combinations
from pathlib import Path

FORMAT = "cad3d-parametric/motion"
# A length in the tables, one measured in a STEP file, and one between two solids, in mm.
TABLE, LENGTH, GAP = 1e-5, 1e-6, 1e-6
# Shared room that is no more than what a kernel makes of two faces that touch, mm³.
TOUCH = 1e-6
# How many angles the solids are tried at, besides those of the STEP files.
TRIED = 24
rad = math.radians
checks, worst = [], {}


def check(what, ok, told=None):
    checks.append({"what": what, "ok": bool(ok), **({} if told is None else {"told": told})})
    if not ok:
        print(f"  NOT SO: {what}: {told}")
    return bool(ok)


def close(what, got, want, within):
    off = max(abs(a - b) for a, b in zip(got, want, strict=True))
    worst[within] = max(worst.get(within, 0.0), off)
    return check(what, off <= within, {"got": list(got), "want": list(want), "off": off, "within": within})


# By hand. For each mechanism, at a driver angle in degrees: `points`, the watched points in the frame
# of the ground; and `moves`, how each part that moves stands against where it stood at the first
# angle `a0`, as a turn about an upright axis through a point, and a push.


def apiece(points):
    """Points each once, however many faces stand round one."""
    out = []
    for p in points:
        if all(math.dist(p, q) > 1e-5 for q in out):
            out.append(p)
    return out


class TwoSlides:
    """Two pins on one shaft about Z through O, each in the slot of a slide of its own: the slide in the
    slot along Y goes along X as the pin does, and the other way about."""

    def __init__(self, due):
        self.pins = {"a": (due["RA"], due["PA"]), "b": (due["RB"], due["PB"])}
        self.strokes = {"slot_a.x": 2 * due["RA"], "slot_b.y": 2 * due["RB"]}

    def pin(self, which, a):
        r, phase = self.pins[which]
        return r * math.cos(rad(a + phase)), r * math.sin(rad(a + phase))

    def points(self, a):
        return {"slot_a": (self.pin("a", a)[0], 0), "slot_b": (0, self.pin("b", a)[1]), "pin_a": self.pin("a", a), "pin_b": self.pin("b", a)}

    def moves(self, a, a0):
        now, then = self.points(a), self.points(a0)
        by = lambda p: (0, (0, 0), tuple(n - t for n, t in zip(now[p], then[p])))
        return {"shaft": (a - a0, (0, 0), (0, 0)), "slide_a": by("slot_a"), "slide_b": by("slot_b")}

    def measured(self, placed, a, faces):
        """The middles of the pins and of the slots, off the round faces themselves."""
        shaft = [f for f in faces(placed["shaft"]) if not f["inward"] and abs(f["r"] - 3) < 1e-9]
        for which in "ab":
            at = self.pin(which, a)
            near = min(shaft, key=lambda f: math.dist((f["x"], f["y"]), at) + (0 if abs(math.hypot(f["x"], f["y"]) - self.pins[which][0]) < 1e-6 else 1))
            close(f"{a}°: pin {which} in the STEP file", (near["x"], near["y"]), at, LENGTH)
            ends = apiece((f["x"], f["y"]) for f in faces(placed[f"slide_{which}"]) if f["inward"])
            check(f"{a}°: slot {which} has two round ends", len(ends) == 2, ends)
            middle = [sum(e[k] for e in ends) / len(ends) for k in (0, 1)]
            close(f"{a}°: the middle of slot {which} in the STEP file", middle, self.points(a)[f"slot_{which}"], LENGTH)


class CrankRodSlide:
    """A crank of radius r, a rod of length l and a slide on a line e beside the middle of the crank."""

    def __init__(self, due):
        self.r, self.l, self.e = due["r"], due["l"], due["e"]
        reach = [math.sqrt((self.l + s * self.r) ** 2 - self.e**2) for s in (1, -1)]
        self.strokes = {"piston.x": reach[0] - reach[1]}

    def points(self, a):
        x, y = self.r * math.cos(rad(a)), self.r * math.sin(rad(a))
        return {"piston": (x + math.sqrt(self.l**2 - (self.e - y) ** 2), self.e)}

    def lean(self, a):
        return math.degrees(math.asin((self.e - self.r * math.sin(rad(a))) / self.l))

    def moves(self, a, a0):
        pin = lambda a: (self.r * math.cos(rad(a)), self.r * math.sin(rad(a)))
        push = tuple(n - t for n, t in zip(pin(a), pin(a0)))
        slide = self.points(a)["piston"][0] - self.points(a0)["piston"][0]
        return {"crank": (a - a0, (0, 0), (0, 0)), "rod": (self.lean(a) - self.lean(a0), pin(a0), push), "piston": (0, (0, 0), (slide, 0))}

    def measured(self, placed, a, faces):
        eyes = apiece((f["x"], f["y"]) for f in faces(placed["rod"]) if f["inward"])
        want = [(self.r * math.cos(rad(a)), self.r * math.sin(rad(a))), self.points(a)["piston"]]
        for w, name in zip(want, ("crank", "slide")):
            close(f"{a}°: the eye of the rod at the {name}", min(eyes, key=lambda e: math.dist(e, w)), w, LENGTH)


class Post:
    """A pin that goes round at radius R, and a post that stands `off` outside that circle at the angle
    `at`; `pin` and `post` are how thick they are, `height` how much of their lengths stands side by
    side. They share room where the middles are nearer than their radii together."""

    def __init__(self, due):
        self.R, self.at, self.S, self.near = due["R"], due["at"], due["R"] + due["off"], (due["pin"] + due["post"]) / 2
        self.radii, self.height = (due["pin"] / 2, due["post"] / 2), due["height"]
        self.strokes = {}
        c = (self.R**2 + self.S**2 - self.near**2) / (2 * self.R * self.S)
        half = math.degrees(math.acos(c)) if c < 1 else 0.0
        self.shared = (self.at - half, self.at + half) if half else None

    def points(self, a):
        return {"pin": (self.R * math.cos(rad(a)), self.R * math.sin(rad(a)))}

    def moves(self, a, a0):
        return {"arm": (a - a0, (0, 0), (0, 0))}

    def apart(self, a):
        return math.sqrt(self.R**2 + self.S**2 - 2 * self.R * self.S * math.cos(rad(a - self.at)))

    def room(self, a):
        """What two round posts share: the lens between two circles, times the height."""
        d, (r, q) = self.apart(a), self.radii
        if d >= r + q:
            return 0.0
        one = lambda r, q: r * r * math.acos((d * d + r * r - q * q) / (2 * d * r))
        if d <= abs(r - q) + 1e-12:
            return math.pi * min(r, q) ** 2 * self.height
        corner = math.sqrt((-d + r + q) * (d + r - q) * (d - r + q) * (d + r + q)) / 2
        return (one(r, q) + one(q, r) - corner) * self.height

    def scanned(self, scan):
        """What the scan of the whole way tells of the pair, against the law of cosines."""
        (told,) = scan["pairs"]
        check("the pair is the pin and the post", {told["a"], told["b"]} == {"arm", "post"}, told)
        check("they share room when and only when the closed form says", (told["status"] == "overlap") == bool(self.shared), told["status"])
        if self.shared and check("one stretch of angles", len(told["overlaps"]) == 1, told["overlaps"]):
            (o,) = told["overlaps"]
            for end, want in zip((o["first"], o["last"]), self.shared):
                check(f"it begins or ends at {want}°", end[0] - 1e-9 <= want <= end[1] + 1e-9, end)
            room = self.room(o["witness"])
            check("as much is shared at the angle it names", room > 0 and abs(room - o["sharedMm3"]) <= 1e-6 * room, (room, o["sharedMm3"]))


KINDS = {"two-slides": TwoSlides, "crank-rod-slide": CrankRodSlide, "post": Post}


def code(content, angle):
    return hashlib.sha256(f"hsa.pose/v1\n{content}\n{angle:.9f}".encode()).hexdigest()


def tables(z, said, due):
    """The path in figures against the closed forms, at every angle that is written down."""
    rows = list(csv.DictReader(io.StringIO(z.read("path.csv").decode())))
    poses = json.loads(z.read("poses.json"))["poses"]
    check("a line for each pose", len(rows) == len(poses) > 0, (len(rows), len(poses)))
    coded = [p for p in poses + said["poses"] if p["poseHash"] != code(said["contentHash"], p["angle"])]
    check("every pose has the code of this content at its angle", not coded, coded[:1])
    off, seen = [], {}
    for row, pose in zip(rows, poses):
        a = float(row["angle.deg"])
        if abs(a - pose["angle"]) > 1e-8:
            check("the lines are those of the poses", False, (a, pose["angle"]))
        at = {p["id"]: p.get("at", p["world"]) for p in pose["probes"]}
        for name, want in due.points(a).items():
            for k, axis in enumerate("xy"):
                got = float(row[f"{name}.{axis}"])
                off.append(max(abs(got - want[k]), abs(at[name][k] - want[k])))
                seen.setdefault(f"{name}.{axis}", []).append(got)
    largest, rms = max(off), math.sqrt(sum(v * v for v in off) / len(off))
    check(f"every watched point is where the closed form has it, within {TABLE} mm", largest <= TABLE, largest)
    whole = said["states"]["pathCoverage"] == "continuous" and abs(float(rows[-1]["angle.deg"]) - float(rows[0]["angle.deg"]) - 360) < 1e-9
    strokes = {}
    if whole and len(rows) >= 361:
        for name, want in due.strokes.items():
            strokes[name] = max(seen[name]) - min(seen[name])
            # Rows a degree apart miss an end by no more than the arc from it to half a degree on.
            check(f"{name} goes {want} mm", want - want * (1 - math.cos(rad(0.5))) - 1e-8 <= strokes[name] <= want + 1e-8, strokes[name])
    spare = csv.DictReader(io.StringIO(z.read("residuals.csv").decode()))
    left = max(max(float(r["largest.mm"]), float(r["largest.deg"])) for r in spare)
    check("the joints are met within 1e-6 mm and degrees", left <= 1e-6, left)
    scan = json.loads(z.read("scan.json"))
    if isinstance(due, Post) and check("the way was scanned", scan):
        due.scanned(scan)
    return {"angles": len(rows), "largestMm": largest, "rmsMm": rms, "strokes": strokes, "largestResidual": left}


def solids(z, said, due, folder, seed):
    """The STEP files, by Open CASCADE."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import step_check as by
    from assembly_check import read_assembly
    from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCP.gp import gp_Ax1, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

    faces = lambda p: by.bores(p["shape"])[0]
    files = {}
    for s in said["poses"]:
        path = folder / s["file"]
        path.write_bytes(z.read(s["file"]))
        files[s["angle"]] = placed = read_assembly(path)
        due.measured(placed, s["angle"], faces)
    if not files:
        return None
    a0, first = next(iter(files.items()))

    def standing(a):
        out = {name: p["shape"] for name, p in first.items()}
        for name, (turn, about, push) in due.moves(a, a0).items():
            t, m = gp_Trsf(), gp_Trsf()
            t.SetRotation(gp_Ax1(gp_Pnt(*about, 0), gp_Dir(0, 0, 1)), rad(turn))
            m.SetTranslation(gp_Vec(*push, 0))
            m.Multiply(t)
            out[name] = BRepBuilderAPI_Transform(first[name]["shape"], m, True).Shape()
        return out

    # The closed forms bring the first file onto the others.
    for a, placed in files.items():
        for name, shape in standing(a).items():
            got, want = by.room(shape), by.room(placed[name]["shape"])
            close(f"{a}°: {name} stands where the closed form puts it", got[0] + got[1], want[0] + want[1], 1e-5)

    scan = json.loads(z.read("scan.json"))
    if not scan:
        return {"steps": len(files), "tried": 0}
    # What the scan proved of each pair, tried where nobody chose to look.
    pairs = {tuple(sorted((p["a"], p["b"]))): p for p in scan["pairs"]}
    check("the scan speaks of every pair", set(pairs) == set(combinations(sorted(first), 2)), sorted(pairs))
    lot, most = random.Random(seed), time.monotonic() + 45
    span = scan["to"] - scan["from"]
    angles = sorted([scan["from"] + span * lot.random() for _ in range(TRIED)] + [p["least"]["at"] for p in pairs.values() if (p.get("least") or {}).get("at") is not None])
    least, tried = {}, 0
    for a in angles:
        if time.monotonic() > most:
            break
        tried += 1
        at = standing(a)
        for (p, q), told in pairs.items():
            shared = any(o["first"][0] - 1e-9 <= a <= o["last"][1] + 1e-9 for o in told.get("overlaps") or [])
            gap = by.gap(at[p], at[q])
            least[p, q] = min(least.get((p, q), math.inf), gap)
            if gap <= GAP:
                room = by.common(at[p], at[q])
                check(f"{a}°: {p} and {q} share room only where the scan says so", room <= TOUCH or shared or told["status"] == "contact", (room, told["status"]))
            elif told["status"] == "clear":
                check(f"{a}°: {p} and {q} are at least as far apart as was proved", gap >= told["gapAtLeastMm"] - GAP, (gap, told["gapAtLeastMm"]))
            elif told["status"] == "overlap":
                inside = any(o["first"][1] + 1e-9 < a < o["last"][0] - 1e-9 for o in told["overlaps"])
                check(f"{a}°: {p} and {q} are apart, and not told to share room", not inside, gap)
    return {
        "reader": f"Open CASCADE, cadquery-ocp {by.metadata.version('cadquery-ocp')}",
        "steps": len(files),
        "seed": seed,
        "tried": tried,
        "asked": len(angles),
        "pairs": [{"a": p, "b": q, "status": pairs[p, q]["status"], "provedAtLeastMm": pairs[p, q].get("gapAtLeastMm"), "leastMeasuredMm": g} for (p, q), g in least.items()],
        "inner": [c for c in by.checks if not c["ok"]],
    }


def main(argv):
    only = "--tables-only" in argv
    argv = [a for a in argv if a != "--tables-only"]
    if not 2 <= len(argv) <= 3:
        print(__doc__, file=sys.stderr)
        return 2
    package, given = Path(argv[0]), json.loads(Path(argv[1]).read_text(encoding="utf-8"))
    due, told, out = KINDS[given["kind"]](given), {"package": package.name}, 0
    told["sha256"] = hashlib.sha256(package.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as folder, zipfile.ZipFile(package) as z:
        names = z.namelist()
        plain = all(n == Path(n).name and "\\" not in n for n in names) and len(set(names)) == len(names)
        check("the names in the package are plain, and each is there once", plain, names)
        said = json.loads(z.read("manifest.json"))
        if said.get("format") != FORMAT:
            print(f"UNCHECKED: {package.name} is a {said.get('format')}", file=sys.stderr)
            return 2
        check("every file is listed", {f["path"] for f in said["files"]} == set(names) - {"manifest.json"}, names)
        for f in said["files"]:
            check(f"{f['path']} is the file listed", hashlib.sha256(z.read(f["path"])).hexdigest() == f["sha256"])
        check("nothing was measured on a real thing, and it says so", said["states"]["physicallyMeasured"] is False)
        told["path"] = tables(z, said, due)
        if only:
            told["solids"], out = "not checked: --tables-only", 2
        else:
            try:
                told["solids"] = solids(z, said, due, Path(folder), int(told["sha256"][:8], 16))
                for c in (told["solids"] or {}).pop("inner", []):
                    checks.append(c)
            except SystemExit:
                told["solids"], out = "not checked: Open CASCADE is not here", 2
    wrong = [c for c in checks if not c["ok"]]
    told.update({"largestOffByBound": {str(k): v for k, v in worst.items()}, "passed": len(checks) - len(wrong), "failed": len(wrong), "wrong": wrong})
    if len(argv) > 2:
        Path(argv[2]).write_text(json.dumps(told, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{package.name}: {told['path']['angles']} angles, largest off {told['path']['largestMm']:.2e} mm, {told['passed']} checks hold, {len(wrong)} do not")
    return 1 if wrong else out


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
