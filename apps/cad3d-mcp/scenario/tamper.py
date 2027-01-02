#!/usr/bin/env python3
"""Changes one thing at a time in a package, works out every checksum and size again, and asks readers
that share no code whether they notice.

    python3 -I apps/cad3d-mcp/scenario/tamper.py PLATE.zip PLATE_STUDIO STEP_PYTHON DXF_PYTHON
    python3 -I apps/cad3d-mcp/scenario/tamper.py LIGHTDOCK.zip PLATE_STUDIO STEP_PYTHON
    python3 -I apps/cad3d-mcp/scenario/tamper.py MORPH_ONE.zip PLATE_STUDIO STEP_PYTHON TRACE.json
    python3 -I apps/cad3d-mcp/scenario/tamper.py DECLARED_PARTS.zip PLATE_STUDIO STEP_PYTHON
    python3 -I apps/cad3d-mcp/scenario/tamper.py WAY.zip PLATE_STUDIO

The first is a sound package: of a plate one with a drawing, of a digit one that stands as a sample of
TRACE.json does, of declared parts the stand of `stand.mjs` at R1, of a way of a tool the one of
`path.mjs` at R1 or R2. PLATE_STUDIO is the program, and the
other two are the Pythons that `step_check.py` and `dxf_check.py` beside this say how to make. A checksum tells of an accident, not of a person, so
none of the changes leaves a wrong one behind. The table says who noticed. This ends with 1 where a
sound package is refused, where a reader breaks, or where the table is other than what is written
beside each change below.

The last changes are ones no reader refuses, and are here so that nobody claims it: no reader looks at
the flat copy of each edge that a STEP file has beside the solid, a DXF drawing has no names on its
circles, and a package has no signature, so when and by what it was made, and when it was approved, is
only told. A digit's package does not hold the trace its stand was taken from: which digit the bars
were on their way to, and of which sample, is known only to who has that file, which is the column
"trace".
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
MANIFEST = "manifest.json"


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Package:
    """The files of a package in their order, to be changed and packed again."""

    def __init__(self, data):
        z = zipfile.ZipFile(io.BytesIO(data))
        self.files = {n: z.read(n) for n in z.namelist()}
        self.manifest = json.loads(self.files.pop(MANIFEST))
        # What each file is said to hold, where a package of this kind says so.
        self.holds = {f["path"]: {"holds": f["holds"]} for f in self.manifest["files"] if "holds" in f}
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
        other = {"holds": None} if self.holds else {}
        self.manifest["files"] = [{"path": n, **self.holds.get(n, other), "bytes": len(b), "sha256": sha(b)} for n, b in self.files.items()]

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


def in_step(text, end=".step"):
    """A change of the text of a STEP file."""
    return lambda p, _: p.edit(end, text)


def more(s, entities):
    """The STEP text with more entities at its end."""
    before, end, rest = s.rpartition("ENDSEC;")
    return f"{before}{entities}\n{end}{rest}"


def listed(s, id):
    """The STEP text with one thing more in the list that has the first solid."""
    return re.sub(r"(=ADVANCED_BREP_SHAPE_REPRESENTATION\('[^']*',\([^)]*)", rf"\1,{id}", s, count=1)


def surface_beside(s):
    """A second look at one side of the part, as a surface beside the solid, which stays as it was."""
    side = re.search(r"(#\d+)=ADVANCED_FACE", s)[1]
    return more(listed(s, "#90002"), f"#90001=OPEN_SHELL('',({side}));\n#90002=SHELL_BASED_SURFACE_MODEL('',(#90001));")


def solid_beside(s):
    """The solid a second time."""
    return listed(solid_apart(s), "#90001")


def solid_apart(s):
    """The solid a second time, in no list."""
    shell = re.search(r"(#\d+)=CLOSED_SHELL", s)[1]
    return more(s, f"#90001=MANIFOLD_SOLID_BREP('',{shell});")


def moved_whole(s):
    """The solid as it was, and the placement listed before it 10 mm along x."""
    place = re.search(r"=ADVANCED_BREP_SHAPE_REPRESENTATION\('[^']*',\((#\d+),", s)[1]
    s = re.sub(rf"({place}=AXIS2_PLACEMENT_3D\(''),#\d+", r"\1,#90001", s)
    return more(s, "#90001=CARTESIAN_POINT('',(10.0,0.0,0.0));")


def without_unit(s):
    """The solid refers to its angles' unit and no longer to that of its lengths."""
    unit = re.search(r"(#\d+)=\(LENGTH_UNIT", s)[1]
    return s.replace(f"GLOBAL_UNIT_ASSIGNED_CONTEXT(({unit},", "GLOBAL_UNIT_ASSIGNED_CONTEXT((")


def centimetres(s):
    return s.replace(".MILLI.", ".CENTI.")


def higher(s):
    """The top of the part 1 mm higher."""
    top = max(float(v) for v in re.findall(r"=CARTESIAN_POINT\('',\([^,)]*,[^,)]*,([^)]*)\)", s))
    return points(s, lambda q: [q[0], q[1], q[2] + 1 if q[2] == top else q[2]])


def product(old, new):
    """Another name for what the file calls `old`, or for the first thing it names."""
    old = "[^']*" if old is None else re.escape(old)
    return lambda s: re.sub(rf"=PRODUCT\('{old}','{old}',", f"=PRODUCT('{new}','{new}',", s, count=1)


def of_part(s, name):
    """What an assembly calls the part `name`: the name and what the part is."""
    return re.search(rf"=PRODUCT\('({name}(?: \([^']*\))?)',", s)[1]


def products_about(a, b):
    """The names of two parts of an assembly changed about."""

    def text(s):
        one, other = of_part(s, a), of_part(s, b)
        s = product(one, "@")(s)
        return product("@", other)(product(other, one)(s))

    return text


def pushed(name):
    """One part of an assembly 1 mm along x, by the placement that puts it there."""

    def text(s):
        put = s[re.search(rf"=NEXT_ASSEMBLY_USAGE_OCCURRENCE\('\d+','{name}',", s).start() :]
        place = re.search(r"=ITEM_DEFINED_TRANSFORMATION\('','',#\d+,(#\d+)\)", put)[1]
        point = re.search(rf"\n{place}=AXIS2_PLACEMENT_3D\('',(#\d+)", s)[1]
        return re.sub(rf"(\n{point}=CARTESIAN_POINT\('',\()([^,]*)", lambda m: m[1] + repr(float(m[2]) + 1), s)

    return text


def flat_copy(s):
    """The first point in the plane, of the flat copy that each edge has in a face beside its line."""
    return re.sub(r"(=CARTESIAN_POINT\('',\()[^,)]*,[^,)]*\)", r"\g<1>1.5,2.5)", s, count=1)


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


def told(at, path, value):
    """Another value in something read from JSON, at a path like `step.solids` or `elements.0.origin`."""
    *way, last = [int(k) if k.isdigit() else k for k in path.split(".")]
    for k in way:
        at = at[k]
    assert at[last] != value, path
    at[last] = value


def in_manifest(path, value):
    return lambda p, _: told(p.manifest, path, value)


def in_json(name, path, value):
    """The same in a file of the package."""

    def change(p, _):
        v = json.loads(p.files[name])
        told(v, path, value)
        p.files[name] = json.dumps(v, ensure_ascii=False, indent=2).encode()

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


def twice(name, text):
    """One more entry with the name of a file, before it, saying something else."""
    return lambda p, _: p.twice.append((p.name(name), text(p.files[p.name(name)])))


def centimetres_of(data):
    return centimetres(data.decode()).encode()


def without(name):
    return lambda p, _: p.files.pop(name)


def renamed(old, new):
    """The files under other names, and the manifest that says so."""

    def change(p, _):
        assert any(old in n for n in p.files), old
        p.files, p.holds = ({n.replace(old, new): v for n, v in d.items()} for d in (p.files, p.holds))

    return change


def changed_about(a, b):
    """What two files hold, the one under the name of the other."""

    def change(p, _):
        one, other = p.name(a), p.name(b)
        p.files[one], p.files[other] = p.files[other], p.files[one]

    return change


def otherwise_made(p, _):
    other = {"kernelVersion": "1", "kernelSource": "0"} if "kernelVersion" in p.manifest else {"appVersion": "9.9.9", "kernel": {"name": "another", "version": "1", "source": "0"}}
    p.manifest.update(other, exportedAt="2001-01-01T00:00:00Z")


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


ALL = {"program", "STEP", "DXF"}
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
    ("STEP in centimetres", in_step(centimetres), {"program", "STEP"}),
    ("no unit of length for the solid", in_step(without_unit), {"program", "STEP"}),
    ("DXF says inches", scaled_dxf(1, "1"), {"program", "DXF"}),
    ("DXF drawn in inches, and says so", scaled_dxf(1 / 25.4, "1"), {"program", "DXF"}),
    ("DXF drawn two to one", scaled_dxf(2, "4"), {"program", "DXF"}),
    ("a surface beside the solid in the STEP file", in_step(surface_beside), {"program", "STEP"}),
    ("the whole plate moved in the STEP file", in_step(moved_whole), {"program", "STEP"}),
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
    ("two entries of one name", twice("holes.csv", lambda b: b.replace(b"through", b"blind")), ALL),
    ("a file in a folder", another("cu/holes.csv"), {"program"}),
    ("one file more", another("ghi-chu.txt"), {"program"}),
    ("no sheet", without("review.svg"), {"program"}),
    # Nobody refuses these. Of the first, the program says that the file is not to the letter its own.
    ("a flat copy of an edge in the STEP file", in_step(flat_copy), set()),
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


PS = {"program", "STEP"}


def in_each_step(*ends):
    """What anybody can do to any STEP file, done to each of these."""
    changes = [
        ("a surface beside the solid", surface_beside, PS),
        ("the solid a second time", solid_beside, PS),
        ("the solid a second time, in no list", solid_apart, {"program"}),
        ("the solid moved", moved_whole, PS),
        ("centimetres", centimetres, PS),
        ("no unit of length for the solid", without_unit, PS),
        ("another product name", product(None, "M8"), {"program"}),
        ("a remark", lambda s: s.replace("DATA;\n", "DATA;\n/* M8 */\n", 1), {"program"}),
    ]
    # An assembly says for itself where its parts go, by a placement and a unit of its own. The other
    # kernel goes by those, and does not look at what the first part has.
    passed_over = (moved_whole, without_unit)
    return [
        (f"{end}: {what}", in_step(text, end), due - {"STEP"} if end == "assembly.step" and text in passed_over else due)
        for end in ends
        for what, text, due in changes
    ]


# The same of a LightDock's package.
ON_DOCK = [
    *in_each_step("base.step", "lid.step", "assembly.step"),
    ("the lid's own file 1 mm higher", in_step(higher, "lid.step"), PS),
    ("the board moved in the assembly", in_step(pushed("board"), "assembly.step"), PS),
    ("two parts' names changed about in the assembly", in_step(products_about("board", "plug"), "assembly.step"), PS),
    ("the board said to be measured in the assembly", in_step(lambda s: product(of_part(s, "board"), "board (envelope)")(s), "assembly.step"), PS),
    ("the base in the file of the lid, and the lid in its", changed_about("base.step", "lid.step"), PS),
    ("the files under the name of another revision", renamed("_R", "_R9"), {"program"}),
    ("a volume in elements.json", in_json("elements.json", "elements.0.measures.volumeMm3", 1.0), PS),
    ("an origin in elements.json", in_json("elements.json", "elements.2.origin.0", 1.5), PS),
    ("the board said to be measured in elements.json", in_json("elements.json", "elements.2.size", "measured"), PS),
    ("a gap in review.json", in_json("review.json", "pairs.1.gapMm", 9.5), PS),
    ("a figure of the project", in_json("project.json", "spec.lid.thickness", 3.5), PS),
    ("the manifest says inches", in_manifest("unit", "inch"), {"program"}),
    ("wider bounds in the manifest", in_manifest("lengthToleranceMm", 5.0), PS),
    ("another code in the manifest", in_manifest("contentHash", "0" * 64), {"program"}),
    ("another revision in the manifest", in_manifest("revision", "R9"), {"program"}),
    ("the manifest says approved for manufacture", in_manifest("statement", YES), {"program"}),
    ("two STEP files of one name", twice("lid.step", centimetres_of), PS),
    ("two entries of one name", twice("elements.json", lambda b: b.replace(b"made", b"held")), PS),
    ("a file in a folder", another("cu/project.json"), {"program"}),
    ("one file more", another("ghi-chu.txt"), {"program"}),
    # Nobody refuses these.
    ("a flat copy of an edge in the STEP file", in_step(flat_copy, "lid.step"), set()),
    ("when and by what it was made", otherwise_made, set()),
    ("the note of the revision", in_json("project.json", "note", YES), set()),
]
# And of a digit's: the program is asked twice, on its own and with the trace.
PT, PTS = {"program", "trace"}, {"program", "trace", "STEP"}
ON_DIGIT = [
    *[(what, change, due | {"trace"}) for what, change, due in in_each_step("bar.step", "tray.step", "assembly.step")],
    ("the bar's own file 1 mm higher", in_step(higher, "bar.step"), PTS),
    ("a bar moved in the assembly", in_step(pushed("a"), "assembly.step"), PTS),
    ("two bars' names changed about in the assembly", in_step(products_about("a", "g"), "assembly.step"), PTS),
    ("the bar in the file of the tray, and the tray in its", changed_about("bar.step", "tray.step"), PTS),
    ("the files under the name of another revision", renamed("_R", "_R9"), PT),
    ("a figure of the project", in_json("project.json", "spec.bar.gap", 5.0), PTS),
    ("the turn in the manifest", in_manifest("stand.turnDegrees", 59.0), PTS),
    ("the mask in the manifest", in_manifest("stand.mask", 6), PTS),
    ("the angle of a bar in the manifest", in_manifest("elements.6.angleDegrees", 1.0), PTS),
    ("the pin of a bar in the manifest", in_manifest("elements.6.pin", "PD2"), PTS),
    ("the manifest says inches", in_manifest("unit", "inch"), PTS),
    ("the manifest calls it a design", in_manifest("label", "Bản thiết kế"), PTS),
    ("the manifest says approved for manufacture", in_manifest("statement", YES), PT),
    ("two STEP files of one name", twice("bar.step", centimetres_of), PTS),
    ("two entries of one name", twice("project.json", lambda b: b.replace(b"spec", b"SPEC")), PTS),
    ("one file more", another("ghi-chu.txt"), PT),
    ("no review", without("review.json"), PT),
    ("a trace of another name", in_manifest("stand.of.trace", "s-0a0a0a0a0a0a0a0a"), PT),
    ("a trace of another checksum", in_manifest("stand.of.sha256", "0a" * 32), PT),
    ("a sample before the first", in_manifest("stand.of.sample", 0), PT),
    ("a sample past the last", in_manifest("stand.of.sample", 25), PT),
    ("a digit of two figures", in_manifest("stand.of.digit", 10), PT),
    # Only who has the trace can tell.
    ("another sample of the trace", in_manifest("stand.of.sample", 3), {"trace"}),
    ("another digit", in_manifest("stand.of.digit", 7), {"trace"}),
    ("another source of the trace", in_manifest("stand.of.source", "fixture"), {"trace"}),
    ("another trace, its name and its checksum", lambda p, _: p.manifest["stand"]["of"].update(trace="s-0a0a0a0a0a0a0a0a", sha256="0a" * 32), {"trace"}),
    # Nobody refuses these.
    ("a flat copy of an edge in the STEP file", in_step(flat_copy, "bar.step"), set()),
    ("when and by what it was made", otherwise_made, set()),
    ("the note of the revision", in_json("project.json", "note", YES), set()),
]


# And of declared parts: the bracket, its flange and a sleeve in each of five holes.


def places_about(a, b):
    """The places of two occurrences changed about in the assembly, their names left where they were."""

    def text(s):
        lines = [re.search(rf"\n#\d+=NEXT_ASSEMBLY_USAGE_OCCURRENCE\('\d+','{re.escape(n)}',[^\n]*", s)[0] for n in (a, b)]
        named = [line.replace(f"'{old}'", f"'{new}'") for line, old, new in zip(lines, (a, b), (b, a))]
        return s.replace(lines[0], "@").replace(lines[1], named[1]).replace("@", named[0])

    return text


def of_another_part(name, part):
    """One occurrence of the assembly made one of another part. Its shape stays what it was, and the
    other kernel goes by that."""

    def text(s):
        made = {n: re.search(rf"\n#\d+=NEXT_ASSEMBLY_USAGE_OCCURRENCE\('\d+','{re.escape(n)}','',#\d+,(#\d+)", s) for n in (name, part)}
        return s.replace(made[name][0], made[name][0].replace(made[name][1], made[part][1]))

    return text


def turned_back(name):
    """One occurrence turned the other way round: the second figure of its x way with the other sign."""

    def text(s):
        put = s[re.search(rf"=NEXT_ASSEMBLY_USAGE_OCCURRENCE\('\d+','{re.escape(name)}',", s).start() :]
        place = re.search(r"=ITEM_DEFINED_TRANSFORMATION\('','',#\d+,(#\d+)\)", put)[1]
        way = re.search(rf"\n{place}=AXIS2_PLACEMENT_3D\('',#\d+,#\d+,(#\d+)", s)[1]
        return re.sub(rf"(\n{way}=DIRECTION\('',\([^,]*,)([^,]*)", lambda m: m[1] + repr(-float(m[2])), s)

    return text


def remodelled(change):
    """The model changed, with every code that is made of it."""

    def whole(p, _):
        project = json.loads(p.files["project.json"])

        def code():
            return sha(f"{project['model']['schema']}\n{json.dumps(project['model'], ensure_ascii=False, separators=(',', ':'))}".encode())

        assert code() == project["contentHash"], "the code of a model is worked out otherwise than here"
        change(project["model"])
        project["contentHash"] = p.manifest["contentHash"] = p.manifest["approval"]["contentHash"] = code()
        p.manifest["approval"]["evidence"] = model_evidence(p.manifest["approval"])
        p.files["project.json"] = json.dumps(project, ensure_ascii=False, indent=2).encode()

    return whole


def model_evidence(a):
    said = "schema meaning project revision contentHash designVersion approvedAt".split()
    path = [dict(sorted(a["path"].items()))] if a.get("path") else []
    sources = [{"sources": a["sourcesSha256"]}] if a.get("sourcesSha256") else []
    return sha(json.dumps([a[k] for k in said] + path + sources, ensure_ascii=False, separators=(",", ":")).encode())


def sourced(change, code=True):
    """Who gave the figures, changed, and with `code` what the approval and a proof say of it."""

    def whole(p, _):
        old = sha(p.files["sources.json"])
        said = json.loads(p.files["sources.json"])
        change(said)
        p.files["sources.json"] = json.dumps(said, ensure_ascii=False, indent=2).encode()
        if code:
            a = p.manifest["approval"]
            assert model_evidence(a) == a["evidence"], "the code of an approval is worked out otherwise than here"
            a["sourcesSha256"] = sha(p.files["sources.json"])
            if "path-proof.json" in p.files:
                p.edit("path-proof.json", lambda s: s.replace(old, a["sourcesSha256"]))
            a["evidence"] = model_evidence(a)

    return whole


def shown_on_the_page(said):
    said["figures"]["parameters.N"]["source"] = {"by": "user", "evidence": {"kind": "page"}}


def model_approval(change, code=True):
    def whole(p, _):
        a = p.manifest["approval"]
        assert model_evidence(a) == a["evidence"], "the code of an approval is worked out otherwise than here"
        change(a)
        if code:
            a["evidence"] = model_evidence(a)

    return whole


def in_table(old, new):
    return lambda p, _: p.edit("bom.csv", lambda s: s.replace(old, new, 1))


ON_MODEL = [
    *in_each_step("part-bracket.step", "part-sleeve.step", "assembly.step"),
    ("the flange's own file 1 mm higher", in_step(higher, "part-flange.step"), PS),
    ("a sleeve moved in the assembly", in_step(pushed("sleeve.2"), "assembly.step"), PS),
    ("two sleeves' places changed about in the assembly", in_step(places_about("sleeve.1", "sleeve.3"), "assembly.step"), PS),
    ("a sleeve turned the other way in the assembly", in_step(turned_back("sleeve.1"), "assembly.step"), PS),
    ("a sleeve made one of the flange in the assembly", in_step(of_another_part("sleeve.2", "flange"), "assembly.step"), {"program"}),
    ("two parts' names changed about in the assembly", in_step(products_about("flange", "sleeve"), "assembly.step"), PS),
    ("a part in the file of another, and that in its", changed_about("part-flange.step", "part-sleeve.step"), PS),
    ("the files under the name of another revision", renamed("_R", "_R9"), PS),
    ("one hole fewer in the model, and its codes", remodelled(lambda m: m["parameters"]["N"].update(value=4)), {"program"}),
    ("a title in the model, and its codes", remodelled(lambda m: m["parts"]["flange"].update(title="M8")), {"program"}),
    ("a figure of the model, and no code", in_json("project.json", "model.parameters.x.value", 1), {"program"}),
    ("an origin in the manifest", in_manifest("occurrences.3.origin.0", 1.5), PS),
    ("a turn in the manifest", in_manifest("occurrences.3.rotation.0.1", 0.5), PS),
    ("a volume in the manifest", in_manifest("definitions.1.measures.volumeMm3", 1.0), PS),
    ("a number of holes in the manifest", in_manifest("definitions.1.measures.throughHoles", 4), {"program"}),
    ("how many of a part in the manifest", in_manifest("definitions.2.quantity", 4), {"program"}),
    ("the box of the whole in the manifest", in_manifest("assembly.bboxMax.2", 15.0), PS),
    ("a value of a parameter in the manifest", in_manifest("parameters.x.value", 99.0), {"program"}),
    ("the manifest says inches", in_manifest("unit", "inch"), {"program"}),
    ("wider bounds in the manifest", in_manifest("lengthToleranceMm", 5.0), PS),
    ("another code in the manifest", in_manifest("contentHash", "0" * 64), {"program"}),
    ("another revision in the manifest", in_manifest("revision", "R9"), {"program"}),
    ("the manifest says approved for manufacture", in_manifest("statement", YES), {"program"}),
    ("a check that was not made", in_manifest("checks.0.covers", YES), {"program"}),
    ("nothing left unchecked", in_manifest("notChecked", []), {"program"}),
    ("how many of a part in bom.csv", in_table(",5,", ",4,"), {"program"}),
    ("a volume in bom.csv", in_table("527.787566", "627.787566"), {"program"}),
    ("a gap in review.json", in_json("review.json", "pairs.near.1.gapMm", 9.5), {"program"}),
    ("two STEP files of one name", twice("part-sleeve.step", centimetres_of), PS),
    ("a file in a folder", another("cu/project.json"), PS),
    ("one file more", another("ghi-chu.txt"), {"program"}),
    ("no table of parts", without("bom.csv"), {"program"}),
    ("the approval of another revision", model_approval(lambda a: a.update(revision="R7")), {"program"}),
    ("the approval of another model", model_approval(lambda a: a.update(contentHash="0" * 64)), {"program"}),
    ("an approval for manufacture", model_approval(lambda a: a.update(meaning=YES)), {"program"}),
    ("the time of the approval, and not its code", model_approval(lambda a: a.update(approvedAt="2001-01-01T00:00:00Z"), code=False), {"program"}),
    ("no approval at all", lambda p, _: p.manifest.pop("approval"), {"program"}),
    ("who gave a figure, and no code", sourced(shown_on_the_page, code=False), {"program"}),
    ("a figure of the sources that is none of the model, and its codes", sourced(lambda v: v["figures"]["parameters.N"].update(value=7)), {"program"}),
    ("a source without a word on who, and its codes", sourced(lambda v: v["figures"]["parameters.N"].update(source={"by": "nobody"})), {"program"}),
    ("one thing less taken for granted, and its codes", sourced(lambda v: v["assumptions"].pop()), {"program"}),
    ("no table of sources", without("sources.json"), {"program"}),
    # Nobody refuses these.
    ("who gave a figure, and its codes", sourced(shown_on_the_page), set()),
    ("the time of the approval, and its code", model_approval(lambda a: a.update(approvedAt="2001-01-01T00:00:00Z")), set()),
    ("a flat copy of an edge in the STEP file", in_step(flat_copy, "part-sleeve.step"), set()),
    ("when and by what it was made", otherwise_made, set()),
    ("the note of the revision", in_json("project.json", "note", YES), set()),
]


# And of a way of a tool, of which some was the user's and some a program's. The solids of such a package
# are looked at by `path_check.py`. This is about who gave what, and the target they gave.


def of_places(change):
    """One figure of sources.json changed: the first of the target's that `change` takes."""
    return lambda said: next(p for p in list(said["figures"]) if p.startswith("target.") and change(said["figures"], p))


def made_the_users(figures, p):
    """An angle that a program chose, told as what the user said."""
    if p.endswith(".to") and figures[p]["source"]["by"] == "agent":
        figures[p]["source"]["by"] = "user"
        return True


def said_to_follow(figures, p):
    """A place of which nothing is known, told as what follows from another by a rule."""
    if p.endswith(".xy") and figures[p]["source"]["by"] == "unknown":
        figures[p]["source"] = {"by": "derived", "from": ["target.start.xy"], "evidence": {"kind": "rule"}}
        return True


def put_elsewhere(p, _):
    """A point of the target moved, with the code of the target where the sources and the proof tell it."""
    old = p.files["target.json"]
    target = json.loads(old)
    target["segments"][1]["at"][0] += 0.01
    new = p.files["target.json"] = json.dumps(target, ensure_ascii=False, separators=(",", ":")).encode()
    for name in ("sources.json", "path-proof.json"):
        p.files[name] = p.files[name].replace(sha(old).encode(), sha(new).encode())


ONLY = {"program"}
ON_WAY = [
    ("an angle made the user's, and no code", sourced(of_places(made_the_users), code=False), ONLY),
    ("a place left out, and its codes", sourced(of_places(lambda f, p: f.pop(p))), ONLY),
    ("a place of no segment, and its codes", sourced(lambda v: v["figures"].update({"target.segments.khong_co.to": v["figures"]["target.start.angle"]})), ONLY),
    ("another value at a place, and its codes", sourced(of_places(lambda f, p: p.endswith(".to") and f[p].update(value=1.5) is None)), ONLY),
    ("what nobody knows made to follow, and its codes", sourced(of_places(said_to_follow)), ONLY),
    ("a person who was made sure of, and its codes", sourced(lambda v: v.update(identityVerified=True)), ONLY),
    ("the sources called those of the whole alone", sourced(lambda v: v.update(schema="hsa.sources/v1")), ONLY),
    ("the package called one of the second form", in_manifest("schemaVersion", 2), ONLY),
    ("a point of the target, with its code", put_elsewhere, ONLY),
    ("a proof that says it was measured", in_json("path-proof.json", "physicallyMeasured", True), ONLY),
    ("no table of sources", without("sources.json"), ONLY),
    # Nobody refuses this: a package has no signature, and who gave a figure is what somebody told.
    ("an angle made the user's, and its codes", sourced(of_places(made_the_users)), set()),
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


def by_program(program, packages, *trace):
    runs = [subprocess.run([program, "verify", p, *trace], capture_output=True, encoding="utf-8", timeout=60) for p in packages]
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
    if not 3 <= len(sys.argv) <= 5:
        sys.exit(__doc__)
    package, program, *others = sys.argv[1:]
    begun = time.monotonic()
    genuine = Path(package).read_bytes()
    files, manifest = Package(genuine).files, Package(genuine).manifest
    kind = {"lightdock/package": "dock", "morph-one/package": "digit", "cad3d-parametric/package": "model", "cad3d-parametric/motion": "way"}.get(manifest.get("format"), "plate")
    if len(others) != {"plate": 2, "digit": 2, "way": 0}.get(kind, 1):
        sys.exit(__doc__)
    step, *last = others or [None]
    readers = {"program": (by_program, program)}
    if step:
        readers["STEP"] = (by_script, step, "assembly_check.py" if kind == "model" else "step_check.py")
    holes = {}
    if kind == "dock":
        changes = ON_DOCK
    elif kind == "model":
        changes = ON_MODEL
    elif kind == "way":
        if "target.json" not in files or manifest["schemaVersion"] != 3:
            sys.exit(f"{package} is of no target whose places are told")
        changes = ON_WAY
    elif kind == "digit":
        if "of" not in (manifest["stand"] or {}):
            sys.exit(f"{package} stands as no sample of a trace")
        readers["trace"] = (by_program, program)
        changes = ON_DIGIT
    else:
        if not any(n.endswith(".dxf") for n in files):
            sys.exit(f"{package} holds no drawing")
        readers["DXF"] = (by_script, *last, "dxf_check.py")
        project = json.loads(files["project.json"])
        assert coded(json.loads(files["project.json"])) == project, "the codes are worked out otherwise than here"
        cells = [line.split(",") for line in files["holes.csv"].decode().split("\r\n")[1:] if line]
        holes = {c[0].strip('"'): (float(c[2]), float(c[3]), float(c[4]) / 2) for c in cells}
        changes = CHANGES + (ON_APPROVAL if "approval" in manifest else [])

    def packed(change):
        p = Package(genuine)
        change(p, holes)
        p.list()
        return p.packed()

    cases = [("the package as it is", genuine, set())]
    cases += [(what, packed(change), due) for what, change, due in changes]
    # Or it would be the packing that is noticed. Last, for a reader has to be sound to the end.
    cases += [("nothing, packed again", packed(lambda p, _: None), set())]
    with tempfile.TemporaryDirectory(prefix="tamper-") as folder, ThreadPoolExecutor(4) as pool:
        paths = [Path(folder, f"{k}.zip") for k in range(len(cases))]
        for path, (_, data, _) in zip(paths, cases):
            path.write_bytes(data)
        # In parts read at the same time, each by one process after another package.
        # A way is worked out anew for every angle, which takes its reader seconds.
        many = 4 if kind == "way" else 15
        parts = [paths[k : k + many] for k in range(0, len(paths), many)]
        columns = [[pool.submit(run, *way, part, *(last if name == "trace" else [])) for part in parts] for name, (run, *way) in readers.items()]
        runs = list(zip(*([said for part in column for said in part.result()] for column in columns)))

    wrong = 0
    print(f"{'changed':54}" + "".join(f"{r:10}" for r in readers).rstrip())
    for (what, _, due), run in zip(cases, runs):
        said = [noticed(*r) for r in run]
        ok = said == [r in due for r in readers]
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
