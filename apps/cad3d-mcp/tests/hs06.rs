//! From the figures written on a drawing to the files a shop receives, through the tools as an
//! agent calls them. The drawing is “HS-06 REV A”, a trial plate; it is not kept here, only the
//! figures written on it. The picture they were read from has the SHA-256
//! 8544fc2be61a4084e0b4d3ce9cdd378d5c1dba8450903a57984d30f11a959f22. What is expected is worked out
//! in this file alone, from those figures, and what was made is read from the text of the STEP and
//! DXF files by readers of this file's own.

mod common;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use common::{Agent, Dir};
use plate_studio::model::sha256_hex;
use plate_studio::package::verify;
use serde_json::{Value, json};
use springrep::ctx::Ctx;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Closer than this two lengths are the same, in millimetres.
const SAME: f64 = 1e-9;

/// Four holes at the corners of a rectangle, as a drawing gives them.
#[derive(Clone, Copy)]
struct Four {
    center: (f64, f64),
    pitch: (f64, f64),
    diameter: f64,
    /// Quarter turns counter-clockwise about its own centre.
    quarters: u32,
}

/// What a drawing says of a plate with two such patterns.
#[derive(Clone, Copy)]
struct Drawing {
    width: f64,
    height: f64,
    thickness: f64,
    a: Four,
    b: Four,
}

const HS06: Drawing = Drawing {
    width: 140.0,
    height: 90.0,
    thickness: 6.0,
    a: Four {
        center: (0.0, 0.0),
        pitch: (100.0, 60.0),
        diameter: 6.0,
        quarters: 0,
    },
    b: Four {
        center: (5.0, 3.0),
        pitch: (64.0, 36.0),
        diameter: 4.0,
        quarters: 0,
    },
};

/// A plate as another one would be drawn: nothing in it is symmetric, nothing is like the first.
const OTHER: Drawing = Drawing {
    width: 173.5,
    height: 111.0,
    thickness: 4.75,
    a: Four {
        center: (-31.25, 8.5),
        pitch: (62.0, 70.4),
        diameter: 7.3,
        quarters: 0,
    },
    b: Four {
        center: (44.0, -12.6),
        pitch: (51.0, 28.5),
        diameter: 3.4,
        quarters: 1,
    },
};

/// A round through hole: its axis and its diameter.
type Hole = (f64, f64, f64);
/// A mistake in reading a drawing.
type Slip = fn(&mut Drawing);

impl Four {
    fn holes(&self) -> Vec<Hole> {
        let mut all = Vec::new();
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            let (mut x, mut y) = (sx * self.pitch.0 / 2.0, sy * self.pitch.1 / 2.0);
            for _ in 0..self.quarters {
                (x, y) = (-y, x);
            }
            all.push((self.center.0 + x, self.center.1 + y, self.diameter));
        }
        all
    }
}

impl Drawing {
    fn holes(&self) -> Vec<Hole> {
        let mut all = self.a.holes();
        all.extend(self.b.holes());
        all
    }

    fn volume(&self) -> f64 {
        let cut: f64 = self.holes().iter().map(|h| PI * h.2 * h.2 / 4.0).sum();
        (self.width * self.height - cut) * self.thickness
    }

    /// The figures as the tools take them.
    fn set(&self) -> Value {
        let mut set = json!({
            "plate.width": self.width, "plate.height": self.height, "plate.thickness": self.thickness,
            "rules.minHoleGap": 3, "rules.minEdgeGap": 3, "rules.source": "Số thử của bài kiểm", "rules.sample": true,
        });
        for (name, f) in [("a", &self.a), ("b", &self.b)] {
            set[format!("{name}.pitchX")] = json!(f.pitch.0);
            set[format!("{name}.pitchY")] = json!(f.pitch.1);
            set[format!("{name}.diameter")] = json!(f.diameter);
            set[format!("{name}.centerX")] = json!(f.center.0);
            set[format!("{name}.centerY")] = json!(f.center.1);
            set[format!("{name}.rotation")] = json!(f.quarters * 90);
        }
        set
    }
}

/// The parts of a STEP file, by number: the name of each and what is in its brackets.
struct Step(BTreeMap<u32, (String, String)>);

impl Step {
    fn read(text: &str) -> Step {
        let mut all = BTreeMap::new();
        for line in text.split(';') {
            let line = line.trim();
            let Some((n, rest)) = line.strip_prefix('#').and_then(|l| l.split_once('=')) else {
                continue;
            };
            let Some((name, inside)) = rest.split_once('(') else {
                continue;
            };
            let inside = inside.strip_suffix(')').expect("it is closed");
            let n = n.trim().parse().expect("a number");
            all.insert(n, (name.trim().to_string(), inside.to_string()));
        }
        Step(all)
    }

    /// The numbers a part points at.
    fn points_at(&self, n: u32) -> Vec<u32> {
        let refs = self.0[&n].1.split('#').skip(1);
        refs.map(|r| {
            let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            r[..end].parse().expect("a number")
        })
        .collect()
    }

    /// The three figures of a point or a direction.
    fn three(&self, n: u32, kind: &str) -> [f64; 3] {
        let (name, inside) = &self.0[&n];
        assert_eq!(name, kind, "#{n}");
        let list = &inside[inside.find('(').expect("a list") + 1..inside.len() - 1];
        let all: Vec<f64> = list
            .split(',')
            .map(|v| v.trim().parse().expect("a figure"))
            .collect();
        all.try_into().expect("three figures")
    }

    fn all(&self, kind: &str) -> Vec<u32> {
        let mut of = Vec::new();
        for (n, (name, _)) in &self.0 {
            if name == kind {
                of.push(*n);
            }
        }
        of
    }

    /// The round holes: each cylinder's axis and diameter. All must stand upright.
    fn holes(&self) -> Vec<Hole> {
        let mut all = Vec::new();
        for n in self.all("CYLINDRICAL_SURFACE") {
            let placed = self.points_at(self.points_at(n)[0]);
            let [x, y, _] = self.three(placed[0], "CARTESIAN_POINT");
            let axis = self.three(placed[1], "DIRECTION");
            assert_eq!((axis[0], axis[1], axis[2].abs()), (0.0, 0.0, 1.0));
            let r = self.0[&n].1.rsplit(',').next().expect("a radius");
            all.push((x, y, 2.0 * r.trim().parse::<f64>().expect("a figure")));
        }
        all
    }

    /// The box round every corner and seam.
    fn size(&self) -> ([f64; 3], [f64; 3]) {
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for n in self.all("VERTEX_POINT") {
            let p = self.three(self.points_at(n)[0], "CARTESIAN_POINT");
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        (low, high)
    }
}

/// Holds a STEP file to a drawing: its box, and the axis and the diameter of every hole.
fn held(step: &str, want: &Drawing) -> Result<(), String> {
    let step = Step::read(step);
    let (low, high) = step.size();
    let (w, h) = (want.width / 2.0, want.height / 2.0);
    let near = |a: f64, b: f64| (a - b).abs() < SAME;
    let edges = [(low, [-w, -h, 0.0]), (high, [w, h, want.thickness])];
    for (is, should) in edges {
        if !(0..3).all(|k| near(is[k], should[k])) {
            return Err(format!("a corner of the box is {is:?}, not {should:?}"));
        }
    }
    let mut left = step.holes();
    for (x, y, d) in want.holes() {
        let same = |h: &Hole| near(h.0, x) && near(h.1, y) && near(h.2, d);
        let Some(k) = left.iter().position(same) else {
            return Err(format!("no hole Ø{d} at ({x}, {y}): {left:?}"));
        };
        left.remove(k);
    }
    left.is_empty()
        .then_some(())
        .ok_or_else(|| format!("holes too many: {left:?}"))
}

fn unpacked(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let mut all = Vec::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).expect("a file");
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("it unpacks");
        all.push((f.name().expect("a name").into_owned(), data));
    }
    all
}

fn text_of(files: &[(String, Vec<u8>)], end: &str) -> String {
    let mut found = files.iter().filter(|(n, _)| n.ends_with(end));
    let (_, data) = found.next().expect("it is in the package");
    String::from_utf8(data.clone()).expect("text")
}

/// Holds everything in the package at `path` that says where a hole is to the drawing.
fn package_held(path: &Path, want: &Drawing) {
    let bytes = std::fs::read(path).expect("the package");
    verify(&bytes, &Ctx::new()).expect("it stands its own check");
    let files = unpacked(&bytes);
    held(&text_of(&files, ".step"), want).expect("the STEP file is the drawing");
    let table = text_of(&files, "holes.csv");
    let mut rows = table.lines();
    assert_eq!(
        rows.next(),
        Some("id,cluster,x,y,diameter,type,unit"),
        "{table}"
    );
    for (row, (x, y, d)) in rows.by_ref().zip(want.holes()) {
        let cells: Vec<&str> = row.split(',').collect();
        let near = |k: usize, v: f64| (cells[k].parse::<f64>().expect("a figure") - v).abs() < SAME;
        assert!(
            near(2, x) && near(3, y) && near(4, d),
            "{row}: {x}, {y}, {d}"
        );
        assert_eq!((cells[5], cells[6]), ("through", "mm"));
    }
    assert!(rows.next().is_none());
    let drawn = circles(&text_of(&files, ".dxf"));
    assert_eq!(drawn.len(), 8);
    for (is, (x, y, d)) in drawn.iter().zip(want.holes()) {
        let near = |is: f64, v: f64| (is - v).abs() < SAME;
        assert!(
            near(is.0, x) && near(is.1, y) && near(is.2, d),
            "{is:?} is drawn at {x}, {y}, {d}"
        );
    }
}

/// The circles of a DXF file, as holes: a code on one line, its value on the next.
fn circles(text: &str) -> Vec<Hole> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut all: Vec<Hole> = Vec::new();
    let mut kind = "";
    for pair in lines.as_chunks::<2>().0 {
        let figure = || pair[1].parse::<f64>().expect("a figure");
        match (pair[0], kind) {
            ("0", _) => {
                kind = pair[1];
                if kind == "CIRCLE" {
                    all.push((f64::NAN, f64::NAN, f64::NAN));
                }
            }
            ("10", "CIRCLE") => all.last_mut().expect("one").0 = figure(),
            ("20", "CIRCLE") => all.last_mut().expect("one").1 = figure(),
            ("40", "CIRCLE") => all.last_mut().expect("one").2 = 2.0 * figure(),
            _ => {}
        }
    }
    all
}

/// Holds what the tools measured on the solid, and once more on the STEP file read back.
fn measured_held(m: &Value, want: &Drawing) {
    let (w, h) = (want.width / 2.0, want.height / 2.0);
    assert_eq!(m["boxMinMm"], json!([-w, -h, 0.0]));
    assert_eq!(m["boxMaxMm"], json!([w, h, want.thickness]));
    assert_eq!((&m["solids"], &m["throughHoles"]), (&json!(1), &json!(8)));
    for part in [m, &m["stepReadBack"]] {
        let volume = part["volumeMm3"].as_f64().expect("a volume");
        let want_volume = want.volume();
        assert!((volume / want_volume - 1.0).abs() < 1e-12, "{volume}");
        for (is, (x, y, d)) in part["holes"]
            .as_array()
            .expect("holes")
            .iter()
            .zip(want.holes())
        {
            assert_eq!(
                (&is["x"], &is["y"], &is["d"]),
                (&json!(x), &json!(y), &json!(d))
            );
            assert_eq!(
                (&is["zMin"], &is["zMax"]),
                (&json!(0.0), &json!(want.thickness))
            );
        }
    }
}

async fn made(a: &Agent, name: &str, d: &Drawing) -> Value {
    a.call("cad_create_plate", json!({ "name": name, "set": d.set() }))
        .await
        .value
}

/// Has a person approve the draft of `p`, saves it as a revision and exports it: the file.
async fn handed_over(a: &Agent, p: &Value, name: &str) -> (Value, String) {
    let id = p["project"].as_str().expect("an id");
    let args = json!({ "project": id, "version": p["version"], "contentHash": p["contentHash"], "name": name });
    let code = a.refused("cad_save_revision", args).await["code"].clone();
    assert!(
        code == "approval_required" || code == "stale_approval",
        "{code}"
    );
    let hash = &p["contentHash"];
    let p = a.approved(id, None).await;
    assert_eq!(p["contentHash"], *hash, "an approval changes no figure");
    let args = json!({ "project": p["project"], "version": p["version"], "contentHash": p["contentHash"], "name": name });
    let saved = a.call("cad_save_revision", args).await.value;
    let args = json!({ "project": p["project"], "revision": saved["revision"], "contentHash": p["contentHash"] });
    let out = a.call("cad_export_verified", args).await.value;
    let file = out["artifact"]["file"]
        .as_str()
        .expect("a path")
        .to_string();
    let bytes = std::fs::read(&file).expect("the file it names");
    assert_eq!(out["artifact"]["sha256"], json!(sha256_hex(&bytes)));
    assert_eq!(out["revision"]["name"], name);
    (out, file)
}

async fn measured(a: &Agent, p: &Value, of: Value) -> Value {
    let mut args = json!({ "project": p["project"], "measure": true });
    for (k, v) in of.as_object().expect("an object") {
        args[k] = v.clone();
    }
    a.call("cad_evaluate", args).await.value["measured"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_agent_makes_r1_of_the_drawing_and_the_next_changes_only_its_thickness() {
    let dir = Dir::new();
    let first = Agent::start(&dir, "claude-code").await;
    let p = made(&first, "Tấm chuyển gá", &HS06).await;
    assert_eq!(p["status"], "meetsRules");
    assert_eq!(p["startingValues"], json!({}), "every figure was given");
    measured_held(&measured(&first, &p, json!({})).await, &HS06);
    // The nearest rims and edge, by hand: √250 between two centres, less a radius of each; and
    // from the holes of A up to the edge.
    let e = &p["evaluation"];
    let least = 250f64.sqrt() - 3.0 - 2.0;
    let gap = e["tightestBetweenHoles"]["value"].as_f64().expect("a gap");
    assert!((gap - least).abs() < SAME, "{gap}");
    assert_eq!(e["tightestToEdge"]["value"], json!(45.0 - 30.0 - 3.0));

    let (_, one) = handed_over(&first, &p, "REV A").await;
    package_held(Path::new(&one), &HS06);
    let r1 = std::fs::read(&one).expect("the file");
    first.stop().await;

    // Another agent, later: it knows the id, or finds it in the list, and has R1 as it was.
    let second = Agent::start(&dir, "codex").await;
    let list = second.call("cad_list_projects", Value::Null).await.value;
    let mut listed = list["projects"].as_array().expect("projects").iter();
    let mine = listed.find(|x| x["project"] == p["project"]);
    assert_eq!(mine.expect("it is listed")["name"], "Tấm chuyển gá");
    let now = second
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(now["contentHash"], p["contentHash"]);
    let kept = now["revisions"][0].clone();
    assert_eq!(
        (&kept["id"], &kept["name"]),
        (&json!("R1"), &json!("REV A"))
    );

    let all = json!([
        "A.NE", "A.NW", "A.SW", "A.SE", "B.NE", "B.NW", "B.SW", "B.SE"
    ]);
    // The thickness is held until the user allows it.
    let mut ask = json!({ "project": p["project"], "version": now["version"], "set": { "plate.thickness": 8 }, "label": "Dày 8 mm" });
    let e = second.refused("cad_propose", ask.clone()).await;
    assert_eq!(
        (&e["code"], &e["locked"]),
        (&json!("locked"), &json!(["thickness"]))
    );
    ask["unlock"] = json!(["thickness"]);
    let q = second.call("cad_propose", ask).await.value;
    assert_eq!(q["stored"], false);
    let sides = json!({ "project": p["project"], "from": "R1", "proposal": q["proposal"] });
    let c = second.call("cad_compare", sides).await.value;
    let changed = c["changes"]["changedFigures"].as_array().expect("figures");
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0]["path"], "plate.thickness");
    assert_eq!(c["changes"]["movedHoles"], json!([]));
    assert_eq!(c["changes"]["unchangedHoles"], all);
    let both =
        json!({ "project": p["project"], "from": "R1", "to": "R1", "proposal": q["proposal"] });
    assert_eq!(
        second.refused("cad_compare", both).await["code"],
        "badRequest"
    );
    // Looked at, and still nothing is written.
    let still = second
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(still["version"], now["version"]);
    let args =
        json!({ "project": p["project"], "proposal": q["proposal"], "version": q["baseVersion"] });
    let thick = second.call("cad_apply", args).await.value;

    let want = Drawing {
        thickness: 8.0,
        ..HS06
    };
    let (_, two) = handed_over(&second, &thick, "Dày 8").await;
    package_held(Path::new(&two), &want);
    measured_held(
        &measured(&second, &p, json!({ "revision": "R2" })).await,
        &want,
    );
    // R1 is what it was: its file to the byte, its figures, and every axis of both.
    assert_ne!(one, two);
    assert_eq!(std::fs::read(&one).expect("the file"), r1);
    package_held(Path::new(&one), &HS06);
    measured_held(
        &measured(&second, &p, json!({ "revision": "R1" })).await,
        &HS06,
    );
    let now = second
        .call("cad_open", json!({ "project": p["project"] }))
        .await
        .value;
    assert_eq!(now["revisions"][0], kept);
    let axes = |file: &str| {
        let bytes = std::fs::read(file).expect("the file");
        Step::read(&text_of(&unpacked(&bytes), ".step")).holes()
    };
    assert_eq!(axes(&one), axes(&two));
    let c = second
        .call(
            "cad_compare",
            json!({ "project": p["project"], "from": "R1", "to": "R2" }),
        )
        .await
        .value;
    assert_eq!(c["changes"]["unchangedHoles"], all);
    assert_eq!(c["changes"]["movedHoles"], json!([]));

    // Moved further, B's corner runs into A's: exactly that pair is named, and there is no file.
    let ask = json!({
        "project": p["project"], "version": now["version"], "unlock": ["b_pattern"],
        "set": { "b.centerX": 16, "b.centerY": 10 }, "label": "Dời cụm B",
    });
    let q = second.call("cad_propose", ask).await.value;
    let moved = Drawing {
        b: Four {
            center: (16.0, 10.0),
            ..want.b
        },
        ..want
    };
    let ((ax, ay, ad), (bx, by, bd)) = (moved.holes()[0], moved.holes()[4]);
    assert_eq!((bx, by), (48.0, 28.0));
    let overlap = (ax - bx).hypot(ay - by) - (ad + bd) / 2.0;
    assert!(overlap < 0.0);
    let findings = q["evaluation"]["findings"].as_array().expect("findings");
    let real: Vec<&Value> = findings
        .iter()
        .filter(|f| f["severity"] == "geometry")
        .collect();
    assert_eq!(real.len(), 1);
    assert_eq!(real[0]["holes"], json!(["A.NE", "B.NE"]));
    let value = real[0]["value"].as_f64().expect("a gap");
    assert!((value - overlap).abs() < SAME, "{value}");
    assert_eq!(q["status"], "noShape");
    let args =
        json!({ "project": p["project"], "proposal": q["proposal"], "version": q["baseVersion"] });
    let bad = second.call("cad_apply", args).await.value;
    let measure = json!({ "project": p["project"], "measure": true });
    assert_eq!(
        second.refused("cad_evaluate", measure).await["code"],
        "noShape"
    );
    let args = json!({ "project": p["project"], "version": bad["version"], "contentHash": bad["contentHash"], "name": "Dời B" });
    // R2's approval is R2's. Even a new one makes no package of a plate that is none.
    assert_eq!(
        second.refused("cad_save_revision", args.clone()).await["code"],
        "stale_approval"
    );
    let mut args = args;
    let id = p["project"].as_str().expect("an id");
    args["version"] = second.approved(id, None).await["version"].clone();
    second.call("cad_save_revision", args).await;
    let args =
        json!({ "project": p["project"], "revision": "R3", "contentHash": bad["contentHash"] });
    assert_eq!(
        second.refused("cad_export_verified", args).await["code"],
        "blocked"
    );
    let folder = Path::new(&two).parent().expect("a folder");
    assert_eq!(std::fs::read_dir(folder).expect("it is there").count(), 2);
    package_held(Path::new(&two), &want);
    second.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_figure_the_drawing_lacks_is_named_and_not_made_up() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "codex").await;
    let mut set = HS06.set();
    let given = set.as_object_mut().expect("figures");
    given.remove("plate.thickness");
    given.remove("rules.minEdgeGap");
    let ask = json!({ "name": "Thiếu chiều dày", "set": set });
    let p = a.call("cad_create_plate", ask.clone()).await.value;
    let left = p["startingValues"].as_object().expect("an object");
    let names: Vec<&str> = left.keys().map(String::as_str).collect();
    assert_eq!(names, ["plate.thickness", "rules.minEdgeGap"]);
    assert_eq!(
        left["plate.thickness"],
        p["draft"]["spec"]["plate"]["thickness"]
    );
    // Not the drawing's: whoever goes on without asking gets another plate.
    assert_ne!(left["plate.thickness"], json!(HS06.thickness));

    // The user gives it. Asked once more for the same project, as after a broken line, it is no
    // longer among what nobody gave.
    let id = &p["project"];
    let e = p["approval"].clone();
    assert_eq!(e["toConfirm"], json!(["plate.thickness"]));
    assert_eq!(p["fieldOrigins"]["plate.thickness"], "defaulted");
    let p = a.approved(id.as_str().expect("an id"), None).await;
    let revision = json!({ "project": id, "version": p["version"], "contentHash": p["contentHash"], "name": "Chưa đủ số" });
    let r = a.call("cad_save_revision", revision).await.value;
    let propose = async |set: Value| {
        let ask = json!({ "project": id, "version": r["version"], "set": set, "unlock": ["thickness", "b_pattern"] });
        a.call("cad_propose", ask).await.value["proposal"].clone()
    };
    let thick = propose(json!({ "plate.thickness": HS06.thickness })).await;
    let late = propose(json!({ "b.diameter": 3.2 })).await;
    let compared = async || {
        let ask = json!({ "project": id, "from": r["revision"], "proposal": late });
        a.call("cad_compare", ask).await.value["outdated"].clone()
    };
    assert_eq!(compared().await, false);
    let apply = json!({ "project": id, "proposal": thick, "version": r["version"] });
    a.call("cad_apply", apply).await;
    assert_eq!(compared().await, true, "the project has gone on without it");
    let again = a.call("cad_create_plate", ask).await.value;
    assert_eq!((&again["project"], &again["already"]), (id, &json!(true)));
    let left = again["startingValues"].as_object().expect("an object");
    assert_eq!(left.keys().collect::<Vec<_>>(), ["rules.minEdgeGap"]);
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plate_of_other_figures_comes_out_as_it_was_drawn() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "codex").await;
    let p = made(&a, "Tấm lệch", &OTHER).await;
    assert_eq!(p["status"], "meetsRules", "{}", p["evaluation"]["findings"]);
    measured_held(&measured(&a, &p, json!({})).await, &OTHER);
    let (_, file) = handed_over(&a, &p, "Bản một").await;
    package_held(Path::new(&file), &OTHER);

    // The mistakes made in reading a drawing. Most leave the box, the number of holes and even the
    // volume as they were: only the axes and the diameters tell.
    let step = text_of(&unpacked(&std::fs::read(&file).expect("the file")), ".step");
    let mistakes: [(&str, Slip); 6] = [
        ("Y down", |d| {
            d.a.center.1 *= -1.0;
            d.b.center.1 *= -1.0;
        }),
        ("Y of B down", |d| d.b.center.1 *= -1.0),
        ("X mirrored", |d| d.a.center.0 *= -1.0),
        ("not turned", |d| d.b.quarters = 0),
        ("half the pitch", |d| d.a.pitch.0 /= 2.0),
        ("the radius for the diameter", |d| d.b.diameter /= 2.0),
    ];
    for (name, slip) in mistakes {
        let mut wrong = OTHER;
        slip(&mut wrong);
        assert!(held(&step, &wrong).is_err(), "{name}");
        let same = (wrong.volume() - OTHER.volume()).abs() < SAME;
        assert_eq!(same, name != "the radius for the diameter", "{name}");
        // Made so by an agent, it is told as it was made: the mistake is there to be seen.
        let q = made(&a, name, &wrong).await;
        let holes = q["evaluation"]["holes"].as_array().expect("holes").iter();
        let told: Vec<Hole> = holes
            .map(|h| {
                let f = |k: &str| h[k].as_f64().expect("a figure");
                (f("x"), f("y"), f("d"))
            })
            .collect();
        assert_eq!(told, wrong.holes(), "{name}");
        assert_ne!(told, OTHER.holes(), "{name}");
    }
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn at_the_edge_and_at_the_limit_no_rounding_decides() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "codex").await;
    let status = async |name: &str, change: Value| {
        let mut set = HS06.set();
        for (k, v) in change.as_object().expect("figures") {
            set[k] = v.clone();
        }
        let p = a
            .call("cad_create_plate", json!({ "name": name, "set": set }))
            .await
            .value;
        let mut blocking = Vec::new();
        for f in p["evaluation"]["findings"].as_array().expect("findings") {
            if f["severity"] != "caution" {
                blocking.push(f.clone());
            }
        }
        (
            p["status"].as_str().expect("a status").to_string(),
            blocking,
        )
    };
    // A's rims on the right and left edges, a ten-thousandth past them, and just within the rule.
    let pitch = |gap: f64| json!({ "a.pitchX": 2.0 * (70.0 - 3.0 - gap) });
    let (touching, why) = status("chạm mép", pitch(0.0)).await;
    assert_eq!(touching, "noShape");
    assert!(
        why.iter()
            .all(|f| f["severity"] == "geometry" && f["edge"].is_string())
    );
    assert_eq!(why.len(), 4);
    assert_eq!(status("qua mép", pitch(-0.0001)).await.0, "noShape");
    let (thin, why) = status("mỏng", pitch(2.9999)).await;
    assert_eq!(thin, "breaksRules");
    // Said to be short, it must not read as if it were as much as the rule asks.
    let said = why[0]["message"].as_str().expect("words");
    assert!(
        !said.contains("còn 3,00 mm") && !said.contains("còn 3 mm"),
        "{said}"
    );
    assert_eq!(status("đủ", pitch(3.0)).await.0, "meetsRules");
    assert_eq!(status("dư", pitch(3.0001)).await.0, "meetsRules");

    // The rule set to the gap there is, and a hair to either side of it.
    let least = 250f64.sqrt() - 5.0;
    let rule = |limit: f64| json!({ "rules.minHoleGap": limit });
    assert_eq!(status("ngưỡng 10,81", rule(10.81)).await.0, "meetsRules");
    assert_eq!(
        status("dưới một chút", rule(least - 1e-6)).await.0,
        "meetsRules"
    );
    let (over, why) = status("trên một chút", rule(least + 1e-3)).await;
    assert_eq!(over, "breaksRules");
    assert_eq!(why[0]["holes"], json!(["A.NE", "B.NE"]));
    assert_eq!(status("ngưỡng 10,82", rule(10.82)).await.0, "breaksRules");
    a.stop().await;
}

/// `step` with the hole at `from` moved by `by` along X: every point on it, and nothing else.
fn with_a_hole_moved(step: &str, from: Hole, by: f64) -> String {
    let near = |p: &[f64]| (p[0] - from.0).hypot(p[1] - from.1) < from.2;
    let mut out = String::new();
    for line in step.split_inclusive('\n') {
        let list = line
            .contains("=CARTESIAN_POINT('',(")
            .then(|| line.split_once("('',(").expect("a list"));
        let Some((head, rest)) = list else {
            out += line;
            continue;
        };
        let (figures, end) = rest.split_once(')').expect("it is closed");
        let mut p: Vec<f64> = figures
            .split(',')
            .map(|v| v.parse().expect("a figure"))
            .collect();
        if near(&p) {
            p[0] += by;
        }
        let all: Vec<String> = p.iter().map(|v| format!("{v:?}")).collect();
        out += &format!("{head}('',({}){end}", all.join(","));
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hole_moved_in_the_file_is_found_though_every_checksum_is_right() {
    let dir = Dir::new();
    let a = Agent::start(&dir, "codex").await;
    let p = made(&a, "Tấm chuyển gá", &HS06).await;
    let (_, file) = handed_over(&a, &p, "REV A").await;
    a.stop().await;
    let mut files = unpacked(&std::fs::read(&file).expect("the file"));
    let step = text_of(&files, ".step");
    let forged = with_a_hole_moved(&step, HS06.holes()[4], 1.0);
    // A plate all the same: one hole elsewhere, the volume, the box and the rest as they were.
    let mut moved = HS06.holes();
    moved[4].0 += 1.0;
    assert_eq!(Step::read(&forged).holes(), moved);
    assert_eq!(Step::read(&forged).size(), Step::read(&step).size());
    assert!(held(&forged, &HS06).is_err());

    // Put in with its checksum and its length made good, in the manifest too.
    for (name, data) in &mut files {
        if name.ends_with(".step") {
            *data = forged.clone().into_bytes();
        }
    }
    let mut manifest: Value =
        serde_json::from_str(&text_of(&files, "manifest.json")).expect("JSON");
    for f in manifest["files"].as_array_mut().expect("files") {
        if f["path"].as_str().expect("a path").ends_with(".step") {
            f["sha256"] = json!(sha256_hex(forged.as_bytes()));
            f["bytes"] = json!(forged.len());
        }
    }
    for (name, data) in &mut files {
        if name == "manifest.json" {
            *data = serde_json::to_vec_pretty(&manifest).expect("JSON");
        }
    }
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in &files {
        z.start_file(name.as_str(), SimpleFileOptions::default())
            .expect("a file");
        z.write_all(data).expect("written");
    }
    let bytes = z.finish().expect("a ZIP").into_inner();
    let why = verify(&bytes, &Ctx::new()).err();
    let why = why.expect("it is not the plate").join(" ");
    assert_eq!(
        why,
        "Đọc lại STEP: không thấy lỗ B.NE tại (37.0000; 21.0000)."
    );
}
