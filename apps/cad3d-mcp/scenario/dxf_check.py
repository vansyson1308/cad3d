#!/usr/bin/env python3
"""Reads the DXF drawing of a plate's package with another reader, and holds it to the project and the
table of holes beside it.

    python3.13 -m venv <folder>
    <folder>/bin/pip install --require-hashes --no-deps --only-binary :all: -r apps/cad3d-mcp/scenario/requirements.txt
    <folder>/bin/python -I apps/cad3d-mcp/scenario/dxf_check.py PACKAGE.zip

The reader is ezdxf, open source: a tool of whoever checks, not a dependency of anything here. Where
each hole and corner belongs is worked out below from the figures the user typed. Ends with 1 where
anything is not so, and with 2 without ezdxf or a drawing, for then nothing has been checked.
"""

import csv
import hashlib
import io
import json
import math
import sys
import zipfile
from collections import Counter

try:
    import ezdxf
except ImportError as e:
    print(f"UNCHECKED: ezdxf is not here ({e}). See scenario/requirements.txt", file=sys.stderr)
    sys.exit(2)

# In mm, whatever the package says: one that names wider bounds would let more through by them.
WITHIN = 1e-6

checks = []


def check(what, ok, told=None):
    checks.append(bool(ok))
    if not ok:
        print(f"  NOT SO: {what}: {told}")


def holes_by_hand(s):
    """Each hole by name, its middle and its radius, from pitches and quarter turns."""
    out = {}
    for name in "ab":
        c = s[name]
        for corner, sx, sy in (("NE", 1, 1), ("NW", -1, 1), ("SW", -1, -1), ("SE", 1, -1)):
            x, y = sx * c["pitchX"] / 2, sy * c["pitchY"] / 2
            for _ in range(c["rotation"] // 90):
                x, y = -y, x
            out[f"{name.upper()}.{corner}"] = (c["centerX"] + x, c["centerY"] + y, c["diameter"] / 2)
    return out


def main():
    z = zipfile.ZipFile(sys.argv[1])
    manifest = json.loads(z.read("manifest.json"))
    files = [f for f in manifest["files"] if f["path"].endswith(".dxf")]
    if len(files) != 1:
        print(f"UNCHECKED: {len(files)} drawings in this package", file=sys.stderr)
        return 2
    check("the archive holds the files of the manifest, once each", sorted(z.namelist()) == sorted(["manifest.json"] + [f["path"] for f in manifest["files"]]), z.namelist())
    data, said = z.read(files[0]["path"]), manifest["drawing"]
    check("the file is the one the manifest names", (hashlib.sha256(data).hexdigest(), len(data)) == (files[0]["sha256"], files[0]["bytes"]))
    project = json.loads(z.read("project.json"))
    check("millimetres in the project and the manifest", project["unit"] == manifest["unit"] == "mm", [project["unit"], manifest["unit"]])
    revision = next(r for r in project["revisions"] if r["id"] == manifest["revision"]["id"])
    spec, within = revision["spec"], WITHIN
    check("a drawing of eight circles published", (said["format"], said["circles"]) == ("DXF", 8), said)

    doc = ezdxf.read(io.StringIO(data.decode("ascii"), newline=None))
    audit = doc.audit()
    check("ezdxf finds nothing to mend", not audit.errors and not audit.fixes, [e.message for e in audit.errors + audit.fixes])
    check("the version the manifest names", doc.dxfversion == said["version"] == "AC1009", doc.dxfversion)
    check("millimetres, one to one", (doc.units, doc.header["$MEASUREMENT"], said["unit"], said["scale"]) == (4, 1, "mm", 1), doc.units)
    outline, holes = said["layers"]["outline"], said["layers"]["holes"]
    for name in (outline, holes):
        layer = doc.layers.get(name)
        check(f"layer {name}: on, thawed, unlocked", layer.is_on() and not layer.is_frozen() and not layer.is_locked())

    space = doc.modelspace()
    # Counted in every block and on every sheet too, where a reader would not show it.
    drawn = Counter((e.dxftype(), e.dxf.layer) for block in doc.blocks for e in block)
    check("an outline, eight circles, no more", drawn == {("POLYLINE", outline): 1, ("CIRCLE", holes): 8}, drawn)

    w, d = spec["plate"]["width"] / 2, spec["plate"]["height"] / 2
    for line in space.query("POLYLINE"):
        at = [tuple(p) for p in line.points()]
        turned = zip(at, at[1:] + at[:1])
        area = abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in turned)) / 2
        check("the outline is closed and straight", line.is_closed and not line.has_arc)
        for corner in ((-w, -d, 0), (w, -d, 0), (w, d, 0), (-w, d, 0)):
            check(f"a corner at {corner}", len(at) == 4 and min(math.dist(p, corner) for p in at) <= within, at)
        check("the outline goes round the plate", abs(area - 4 * w * d) <= 2 * within * (w + d), area)

    rows = list(csv.DictReader(io.StringIO(z.read("holes.csv").decode())))
    check("holes.csv says through and millimetres of each", {(r["type"], r["unit"]) for r in rows} == {("through", "mm")}, rows)
    table = {r["id"]: (float(r["x"]), float(r["y"]), float(r["diameter"]) / 2) for r in rows}
    hand = holes_by_hand(spec)
    check("holes.csv lists the same holes", sorted(table) == sorted(hand), sorted(table))
    circles = [(*c.dxf.center, c.dxf.radius) for c in space.query("CIRCLE") if tuple(c.dxf.extrusion) == (0, 0, 1)]
    for name, (x, y, r) in hand.items():
        # The nearest is its own: no two holes of a plate that passed lie within a hair of each other.
        one = min(circles, key=lambda c: math.dist(c[:2], (x, y)), default=(math.inf,) * 4)
        check(f"{name} as the project has it", math.dist(one, (x, y, 0, r)) <= within, one)
        tx, ty, tr = table.get(name, (math.inf,) * 3)
        check(f"{name} as holes.csv has it", math.dist(one, (tx, ty, 0, tr)) <= within, one)

    print(f"{sum(checks)} of {len(checks)} hold, read by ezdxf {ezdxf.__version__}")
    return 0 if all(checks) else 1


if __name__ == "__main__":
    sys.exit(main())
