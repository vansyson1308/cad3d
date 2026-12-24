#!/usr/bin/env python3
"""Changes one thing at a time in a plate's package, works out every checksum and size again, and asks
three readers that share no code whether they notice.

    python3 -I apps/cad3d-mcp/scenario/tamper.py PACKAGE.zip PLATE_STUDIO STEP_PYTHON DXF_PYTHON

PACKAGE.zip is a sound package with a drawing, PLATE_STUDIO the program, and the other two are the
Pythons that `step_check.py` and `dxf_check.py` beside this say how to make. A checksum tells of an
accident, not of a person, so none of the changes leaves a wrong one behind. The table says who
noticed. This ends with 1 where a sound package is refused, where a reader breaks, or where the
table is other than what is written beside each change below.

The last changes are ones no reader refuses, and are here so that nobody claims it: no reader looks at
the flat copy of each edge that a STEP file has beside the solid, a DXF drawing has no names on its
circles, and a package has no signature, so when and by what it was made, and when it was approved, is
only told.
"""

import hashlib
import io
import json
import re
import subprocess
import sys
import tempfile
import time
import warnings
import zipfile
from concurrent.futures import ThreadPoolExecutor
from decimal import Decimal
from pathlib import Path

HERE = Path(__file__).resolve().parent
READERS = ("program", "STEP", "DXF")
MANIFEST = "manifest.json"


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Package:
    """The files of a package in their order, to be changed and packed again."""

    def __init__(self, data):
        z = zipfile.ZipFile(io.BytesIO(data))
        self.files = {n: z.read(n) for n in z.namelist()}
        self.manifest = json.loads(self.files.pop(MANIFEST))
        self.twice = []

    def name(self, end):
        return next(n for n in self.files if n.endswith(end))

    def edit(self, end, change):
        """Changes the text of the file whose name ends so. A change that changes nothing is a fault here."""
        name = self.name(end)
        old = self.files[name].decode()
        new = change(old)
        assert new != old, f"nothing changed in {name}"
        self.files[name] = new.encode()

    def list(self):
        """The manifest's list, worked out from the files as they are now."""
        self.manifest["files"] = [{"path": n, "bytes": len(b), "sha256": sha(b)} for n, b in self.files.items()]

    def packed(self):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z, warnings.catch_warnings():
            warnings.simplefilter("ignore")  # Of the second entry of a name, which is meant.
            whole = json.dumps(self.manifest, ensure_ascii=False, indent=2).encode()
            for name, data in [*self.twice, *self.files.items(), (MANIFEST, whole)]:
                z.writestr(name, data)
        return out.getvalue()


# The codes of a project, worked out as the program does.


def plain(v):
    """The shortest figure that is this number, never with an exponent."""
    return str(int(v)) if v == int(v) else format(Decimal(repr(v)), "f")


def quote(s):
    return json.dumps(s, ensure_ascii=False)


def content_hash(s):
    lines = ["plate-studio/spec@1", "unit=mm"]
    lines += [f"plate.{k}={plain(s['plate'][k])}" for k in ("width", "height", "thickness")]
    fields = ("pitchX", "pitchY", "diameter", "centerX", "centerY", "rotation")
    lines += [f"{n}.{k}={plain(s[n][k])}" for n in "ab" for k in fields]
    r = s["rules"]
    lines += [f"rules.{k}={plain(r[k])}" for k in ("minHoleGap", "minEdgeGap")]
    lines += [f"rules.source={quote(r['source'])}", f"rules.sample={str(r['sample']).lower()}"]
    return sha(("\n".join(lines) + "\n").encode())


def revision_hash(r, parent):
    locks = ",".join(str(r["locks"][k]).lower() for k in ("aPattern", "bPattern", "bRotation", "plateSize"))
    lines = [
        "plate-studio/revision@1",
        f"id={r['id']}",
        f"name={quote(r['name'])}",
        f"createdAt={r['createdAt']}",
        f"parent={r['parent'] or '-'}",
        f"parentHash={parent}",
        f"baseline={r['baseline'] or '-'}",
        f"locks={locks}",
        f"note={quote(r['note'])}",
        f"content={r['contentHash']}",
    ]
    return sha(("\n".join(lines) + "\n").encode())


def coded(project):
    """The project with every code worked out again."""
    codes = {None: "-"}
    for r in project["revisions"]:
        r["contentHash"] = content_hash(r["spec"])
        r["revisionHash"] = codes[r["id"]] = revision_hash(r, codes[r["parent"]])
    return project


# The changes. Each takes the package and the holes of its table, by name: x, y and radius.


def points(step, moved):
    """The STEP text with every point in space where `moved` puts it."""

    def one(m):
        p = [float(v) for v in m[2].split(",")]
        return m[1] + ",".join(repr(v) for v in (moved(p) if len(p) == 3 else p)) + ")"

    return re.sub(r"(=CARTESIAN_POINT\('',\()([^)]*)\)", one, step)


def swap_in_step(a, b):
    def change(p, holes):
        def moved(q):
            for (x, y, r), (to_x, to_y, _) in ((holes[a], holes[b]), (holes[b], holes[a])):
                if (q[0] - x) ** 2 + (q[1] - y) ** 2 < (r * 1.01) ** 2:
                    return [q[0] - x + to_x, q[1] - y + to_y, q[2]]
            return q

        p.edit(".step", lambda s: points(s, moved))

    return change


def surface_beside(p, _):
    """A second look at one side of the plate, as a surface beside the solid, which stays as it was."""

    def text(s):
        side = re.search(r"(#\d+)=ADVANCED_FACE", s)[1]
        more = f"#90001=OPEN_SHELL('',({side}));\n#90002=SHELL_BASED_SURFACE_MODEL('',(#90001));\n"
        s = re.sub(r"(=ADVANCED_BREP_SHAPE_REPRESENTATION\('[^']*',\([^)]*)", r"\1,#90002", s)
        entities, end, rest = s.rpartition("ENDSEC;")
        return entities + more + end + rest

    p.edit(".step", text)


def moved_whole(p, _):
    """The solid as it was, and the placement listed before it 10 mm along x."""

    def text(s):
        place = re.search(r"=ADVANCED_BREP_SHAPE_REPRESENTATION\('[^']*',\((#\d+),", s)[1]
        s = re.sub(rf"({place}=AXIS2_PLACEMENT_3D\(''),#\d+", r"\1,#90001", s)
        entities, end, rest = s.rpartition("ENDSEC;")
        return entities + "#90001=CARTESIAN_POINT('',(10.0,0.0,0.0));\n" + end + rest

    p.edit(".step", text)


def without_unit(p, _):
    """The solid refers to its angles' unit and no longer to that of its lengths."""

    def text(s):
        unit = re.search(r"(#\d+)=\(LENGTH_UNIT", s)[1]
        return s.replace(f"GLOBAL_UNIT_ASSIGNED_CONTEXT(({unit},", "GLOBAL_UNIT_ASSIGNED_CONTEXT((")

    p.edit(".step", text)


def flat_copy(p, _):
    """The first point in the plane, of the flat copy that each edge has in a face beside its line."""
    p.edit(".step", lambda s: re.sub(r"(=CARTESIAN_POINT\('',\()[^,)]*,[^,)]*\)", r"\g<1>1.5,2.5)", s, count=1))


def groups(text, change):
    """The DXF text with `change` made to its list of codes and values."""
    lines = text.split("\r\n")
    pairs = [list(p) for p in zip(lines[::2], lines[1::2])]
    change(pairs)
    return "\r\n".join(v for p in pairs for v in p) + "\r\n"


def swap_in_dxf(a, b):
    def change(p, holes):
        def moved(pairs):
            at = {}
            for k in (k for k, g in enumerate(pairs) if g[1] == "CIRCLE"):
                xy = [next(g for g in pairs[k:] if g[0].strip() == code) for code in ("10", "20")]
                where = [float(g[1]) for g in xy]
                at[min(holes, key=lambda n: abs(holes[n][0] - where[0]) + abs(holes[n][1] - where[1]))] = xy
            for one, other in zip(at[a], at[b]):
                one[1], other[1] = other[1], one[1]

        p.edit(".dxf", lambda s: groups(s, moved))

    return change


def scaled_dxf(by, unit):
    def change(p, _):
        def drawn(pairs):
            head = next(k for k, g in enumerate(pairs) if g[1] == "ENTITIES")
            for g in pairs[head:]:
                if g[0].strip() in ("10", "20", "40"):
                    g[1] = repr(float(g[1]) * by)
            pairs[next(k for k, g in enumerate(pairs) if g[1] == "$INSUNITS") + 1][1] = unit

        p.edit(".dxf", lambda s: groups(s, drawn))

    return change


def hidden_circle(p, _):
    """A return alone ends a line for some readers and not for others, so only some see the circle."""
    comment = "\r".join(["x", "0", "CIRCLE", "8", "HOLES", "10", "0", "20", "0", "30", "0", "40", "5"])

    def text(s):
        drawn, end, rest = s.rpartition("  0\r\nENDSEC")
        return f"{drawn}999\r\n{comment}\r\n{end}{rest}"

    p.edit(".dxf", text)


def rows(change):
    """A change of the table of holes, as rows of cells by the name of the hole."""

    def whole(p, _):
        def text(s):
            lines = s.split("\r\n")
            cells = {line.split(",")[0].strip('"'): line.split(",") for line in lines[1:] if line}
            change(cells)
            return "\r\n".join([lines[0], *(",".join(c) for c in cells.values()), ""])

        p.edit("holes.csv", text)

    return whole


def swap_in_rows(a, b):
    def change(cells):
        cells[a][2:4], cells[b][2:4] = cells[b][2:4], cells[a][2:4]

    return rows(change)


def in_inches(cells):
    for c in cells.values():
        c[2:5] = [repr(float(v) / 25.4) for v in c[2:5]]
        c[6] = "inch"


def on_sheet(change):
    """A change of the lines of the sheet, in place."""

    def whole(p, _):
        def text(s):
            lines = s.split("\n")
            change(lines)
            return "\n".join(lines)

        p.edit("review.svg", text)

    return whole


def circle(lines, name):
    return next(k for k, line in enumerate(lines) if f'data-hole="{name}"' in line)


def row(lines, name):
    """Where the table's row of a hole starts: its name, then X, Y and the diameter, a line each."""
    return next(k for k, line in enumerate(lines) if line.endswith(f'font-size="2.9">{name}</text>'))


def worded(line, words):
    return line[: line.index(">") + 1] + words + "</text>"


def swap_circles(a, b):
    def change(lines):
        i, j = circle(lines, a), circle(lines, b)
        at = [re.search(r'cx="[^"]*" cy="[^"]*"', lines[k])[0] for k in (i, j)]
        lines[i], lines[j] = lines[i].replace(at[0], at[1]), lines[j].replace(at[1], at[0])

    return on_sheet(change)


def swap_figures(a, b):
    def change(lines):
        i, j = row(lines, a), row(lines, b)
        for k in (1, 2):
            words = [re.search(r">([^<]*)<", lines[n + k])[1] for n in (i, j)]
            lines[i + k], lines[j + k] = worded(lines[i + k], words[1]), worded(lines[j + k], words[0])

    return on_sheet(change)


def diameter_on_sheet(lines):
    k = row(lines, "B.NE") + 3
    lines[k] = worded(lines[k], "9,9")


def said_on_sheet(old, new):
    """Other words in the first place that has the old ones."""
    return lambda p, _: p.edit("review.svg", lambda s: s.replace(f">{old}</text>", f">{new}</text>", 1))


def thickness_on_sheet(lines):
    """The third size drawn, after the width and the height."""
    k = [k for k, line in enumerate(lines) if 'font-size="3.2"' in line][2]
    lines[k] = worded(lines[k], "99")


def in_manifest(path, value):
    """Another value in the manifest, at a path like `step.solids`."""

    def change(p, _):
        *way, last = path.split(".")
        at = p.manifest
        for k in way:
            at = at[k]
        assert at[last] != value, path
        at[last] = value

    return change


def spec_of(p):
    project = json.loads(p.files["project.json"])
    return next(r for r in project["revisions"] if r["id"] == p.manifest["revision"]["id"])["spec"]


def thicker_step(p, _):
    h = spec_of(p)["plate"]["thickness"]
    p.edit(".step", lambda s: points(s, lambda q: [q[0], q[1], h + 2 if q[2] == h else q[2]]))


def thicker_box(p, _):
    p.manifest["step"]["bboxMax"][2] += 2


def thicker_project(p, _):
    """The project says 2 mm more, and the manifest says all that follows from it."""
    project, told = json.loads(p.files["project.json"]), p.manifest
    id = told["revision"]["id"]
    old = spec_of(p)["plate"]["thickness"]
    for s in [r["spec"] for r in project["revisions"] if r["id"] == id] + [project["draft"]["spec"]]:
        s["plate"]["thickness"] = old + 2
    coded(project)
    p.files["project.json"] = json.dumps(project, ensure_ascii=False, indent=2).encode()
    now = next(r for r in project["revisions"] if r["id"] == id)
    told["revision"].update({k: now[k] for k in ("contentHash", "revisionHash")})
    told["step"]["bboxMax"][2] = old + 2
    for k in ("volumeMm3", "expectedVolumeMm3"):
        told["step"][k] *= (old + 2) / old


def project_unit(p, _):
    p.edit("project.json", lambda s: s.replace('"unit": "mm"', '"unit": "inch"', 1))


def another(name, text=b"M8 in place of M6.\r\n"):
    return lambda p, _: p.files.update({name: text})


def twice(p, _):
    p.twice.append(("holes.csv", p.files["holes.csv"].replace(b"through", b"blind")))


def without_sheet(p, _):
    del p.files["review.svg"]


def otherwise_made(p, _):
    p.manifest.update(appVersion="9.9.9", exportedAt="2001-01-01T00:00:00Z")
    p.manifest["kernel"] = {"name": "another", "version": "1", "source": "0"}


def evidence(a):
    """The code of an approval, as the program works it out."""
    said = "schema meaning project revision contentHash designVersion source fieldOrigins confirmed approvedAt".split()
    return sha(json.dumps([a[k] for k in said], ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode())


def approval(change, code=True):
    """The approval in the manifest, changed, with its code worked out again or as it was."""

    def whole(p, _):
        a = p.manifest["approval"]
        assert evidence(a) == a["evidence"], "the code of an approval is worked out otherwise than here"
        before = json.dumps(a)
        change(a)
        assert json.dumps(a) != before
        if code:
            a["evidence"] = evidence(a)

    return whole


ALL = set(READERS)
A, B, C = "A.NE", "B.NE", "A.SW"
YES = "Hình học đã được duyệt để sản xuất."
# What is changed, how, and who can and must notice.
CHANGES = [
    ("two centres changed about in the STEP file", swap_in_step(A, B), {"program", "STEP"}),
    ("two centres changed about in the DXF file", swap_in_dxf(A, B), {"program", "DXF"}),
    ("two centres changed about in holes.csv", swap_in_rows(A, B), ALL),
    ("two circles changed about on the sheet", swap_circles(A, B), {"program"}),
    ("two rows' figures changed about on the sheet", swap_figures(A, B), {"program"}),
    ("two holes of one size changed about in the STEP file", swap_in_step(A, C), {"program", "STEP"}),
    ("two holes of one size changed about in holes.csv", swap_in_rows(A, C), ALL),
    ("two holes of one size changed about on the sheet", swap_figures(A, C), {"program"}),
    ("STEP in centimetres", lambda p, _: p.edit(".step", lambda s: s.replace(".MILLI.", ".CENTI.")), {"program", "STEP"}),
    ("no unit of length for the solid", without_unit, {"program", "STEP"}),
    ("DXF says inches", scaled_dxf(1, "1"), {"program", "DXF"}),
    ("DXF drawn in inches, and says so", scaled_dxf(1 / 25.4, "1"), {"program", "DXF"}),
    ("DXF drawn two to one", scaled_dxf(2, "4"), {"program", "DXF"}),
    ("a surface beside the solid in the STEP file", surface_beside, {"program", "STEP"}),
    ("the whole plate moved in the STEP file", moved_whole, {"program", "STEP"}),
    ("a circle in a comment of the DXF file", hidden_circle, {"program", "DXF"}),
    ("holes.csv in inches, and says so", rows(in_inches), ALL),
    ("the sheet says inches", said_on_sheet("Đơn vị: mm", "Đơn vị: inch"), {"program"}),
    ("the project says inches", project_unit, ALL),
    ("the manifest says inches", in_manifest("unit", "inch"), ALL),
    ("the manifest says inches of the drawing", in_manifest("drawing.unit", "inch"), {"program", "DXF"}),
    ("thickness in the STEP file", thicker_step, {"program", "STEP"}),
    ("thickness in the project, its codes and the manifest", thicker_project, {"program", "STEP"}),
    ("thickness on the sheet", on_sheet(thickness_on_sheet), {"program"}),
    ("thickness in the manifest", thicker_box, {"program", "STEP"}),
    ("a diameter on the sheet", on_sheet(diameter_on_sheet), {"program"}),
    ("the manifest's volume", in_manifest("step.volumeMm3", 1.0), {"program", "STEP"}),
    ("the manifest's number of holes", in_manifest("step.throughHoles", 4), {"program", "STEP"}),
    ("wider bounds in the manifest", in_manifest("step.lengthToleranceMm", 5.0), {"program", "STEP"}),
    ("the manifest says approved for manufacture", in_manifest("review.statement", YES), {"program"}),
    ("the sheet says approved for manufacture", said_on_sheet("Chưa phải bản duyệt để sản xuất", YES), {"program"}),
    ("two entries of one name", twice, ALL),
    ("a file in a folder", another("cu/holes.csv"), {"program"}),
    ("one file more", another("ghi-chu.txt"), {"program"}),
    ("no sheet", without_sheet, {"program"}),
    # Nobody refuses these. Of the first, the program says that the file is not to the letter its own.
    ("a flat copy of an edge in the STEP file", flat_copy, set()),
    ("two holes of one size changed about in the DXF file", swap_in_dxf(A, C), set()),
    ("when and by what it was made", otherwise_made, set()),
]
# The same for a package that holds the approval of its revision; those of before round 7 hold none.
ON_APPROVAL = [
    ("the approval of another revision", approval(lambda a: a.update(revision="R7")), {"program"}),
    ("the approval of other figures", approval(lambda a: a.update(contentHash="0" * 64)), {"program"}),
    ("a default that nobody was shown", approval(lambda a: a["fieldOrigins"].update({"plate.thickness": "defaulted"})), {"program"}),
    ("a figure confirmed that was another", approval(lambda a: a["confirmed"].update({"plate.thickness": 1.0})), {"program"}),
    ("an approval of nothing it was held against", approval(lambda a: a.update(source={"kind": "none"})), {"program"}),
    ("a drawing under a code that is none", approval(lambda a: a.update(source={"kind": "drawing", "sha256": "a" + "ấ" * 8, "bytes": 1, "mediaType": "image/png", "width": 1, "height": 1})), {"program"}),
    ("a hand that signs with more than an id", approval(lambda a: a.update(source={"kind": "manual", "id": "manual-00000000, " + YES})), {"program"}),
    ("a line of its own after the time", approval(lambda a: a.update(approvedAt="2026-12-24T09:00:00Z\n  " + YES)), {"program"}),
    ("an approval for manufacture", approval(lambda a: a.update(meaning=YES)), {"program"}),
    ("the time of the approval, and not its code", approval(lambda a: a.update(approvedAt="2001-01-01T00:00:00Z"), code=False), {"program"}),
    # Nobody refuses these: the code is no signature, and an older package has no approval either.
    ("the time of the approval, and its code", approval(lambda a: a.update(approvedAt="2001-01-01T00:00:00Z")), set()),
    ("no approval at all", lambda p, _: p.manifest.pop("approval"), set()),
]


# Runs one reader on each package in turn, as if on that alone, but loads its libraries once: the
# other kernel takes a second to load and a third of one to read a plate.
ONE_BY_ONE = """
import contextlib, io, json, os, runpy, sys, traceback
answers = os.fdopen(os.dup(1), "w")
os.dup2(2, 1)  # The other kernel writes there past Python.
script, *packages = sys.argv[1:]
for package in packages:
    sys.argv, code, out = [script, package], 0, io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        try:
            runpy.run_path(script, run_name="__main__")
        except SystemExit as e:
            code = e.code
        except Exception:
            code = traceback.print_exc() or 3
    print(json.dumps([code, out.getvalue()]), file=answers)
"""


def by_program(program, packages):
    runs = [subprocess.run([program, "verify", p], capture_output=True, encoding="utf-8", timeout=60) for p in packages]
    return [(r.returncode, r.stderr) for r in runs]


def by_script(python, script, packages):
    command = [python, "-I", "-c", ONE_BY_ONE, HERE / script, *packages]
    r = subprocess.run(command, capture_output=True, encoding="utf-8", timeout=100)
    said = [json.loads(line) for line in r.stdout.splitlines()]
    return said + [(r.returncode, r.stderr)] * (len(packages) - len(said))


def noticed(code, words):
    """Whether a reader noticed something, or None where it broke and so said nothing of the package."""
    if code == 0:
        return False
    return True if code == 1 and ("NOT SO: " in words or "Lỗi: " in words) else None


def main():
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    package, program, step, dxf = sys.argv[1:]
    begun = time.monotonic()
    genuine = Path(package).read_bytes()
    files = Package(genuine).files
    if not any(n.endswith(".dxf") for n in files):
        sys.exit(f"{package} holds no drawing")
    project = json.loads(files["project.json"])
    assert coded(json.loads(files["project.json"])) == project, "the codes are worked out otherwise than here"
    cells = [line.split(",") for line in files["holes.csv"].decode().split("\r\n")[1:] if line]
    holes = {c[0].strip('"'): (float(c[2]), float(c[3]), float(c[4]) / 2) for c in cells}

    def packed(change):
        p = Package(genuine)
        change(p, holes)
        p.list()
        return p.packed()

    cases = [("the package as it is", genuine, set())]
    cases += [(what, packed(change), due) for what, change, due in CHANGES + (ON_APPROVAL if "approval" in Package(genuine).manifest else [])]
    # Or it would be the packing that is noticed. Last, for a reader has to be sound to the end.
    cases += [("nothing, packed again", packed(lambda p, _: None), set())]
    with tempfile.TemporaryDirectory(prefix="tamper-") as folder, ThreadPoolExecutor() as pool:
        paths = [Path(folder, f"{k}.zip") for k in range(len(cases))]
        for path, (_, data, _) in zip(paths, cases):
            path.write_bytes(data)
        columns = [
            pool.submit(by_program, program, paths),
            pool.submit(by_script, step, "step_check.py", paths),
            pool.submit(by_script, dxf, "dxf_check.py", paths),
        ]
        runs = list(zip(*(c.result() for c in columns)))

    wrong = 0
    print(f"{'changed':54}" + "".join(f"{r:10}" for r in READERS).rstrip())
    for (what, _, due), run in zip(cases, runs):
        said = [noticed(*r) for r in run]
        ok = said == [r in due for r in READERS]
        words = "".join(f"{ {True: 'noticed', False: '-', None: 'BROKE'}[s]:10}" for s in said)
        print(f"{what:54}{words}{'' if ok else 'NOT AS IT SHOULD BE'}".rstrip())
        if not ok:
            wrong += 1
            for _, told in run:
                print("\n".join(f"      {line}" for line in told.splitlines()))
    print(f"{len(cases) - wrong} of {len(cases)} as they should be, in {time.monotonic() - begun:.0f} s")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
