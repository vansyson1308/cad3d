//! The tools for Plate Studio's plates: a rectangle with two patterns of four through holes, and
//! the shop's rules for the material left between them. Every one asks the workbench; what is
//! done here is only to say it briefly.

use std::collections::BTreeMap;

use plate_studio::package::verify;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{RoleServer, schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use springrep::ctx::Ctx;

use crate::exports;
use crate::link::{Link, Trouble};
use crate::server::{Answer, Cad, Told, by};

/// Figures by name. The names are the paths of the draft, such as `b.pitchX`.
type Set = BTreeMap<String, Value>;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct List {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// The project's id, such as p-0123456789ab, or its exact name.
    project: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The project's name, at most 80 characters. A name already taken gets a number.
    name: String,
    /// Figures to start with, by path, e.g. {"plate.width": 180, "a.pitchX": 120}. Those left out
    /// take the values of a plain starting plate. Paths as in plate_open_project's draft.spec:
    /// plate.width|height|thickness, a|b.pitchX|pitchY|diameter|centerX|centerY|rotation,
    /// rules.minHoleGap|minEdgeGap|source|sample.
    #[serde(default)]
    set: Set,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The project's id or exact name.
    project: String,
    /// The version you last read. The edit is refused if the project has changed since.
    version: u64,
    /// The figures to change, by path, e.g. {"b.pitchX": 66, "b.rotation": 90}. Everything else
    /// stays as it is. locks.bRotation and locks.plateSize (booleans) say what the search for
    /// alternatives must leave alone. Figures in rules are the shop's: change them only when the
    /// user gives them, and put who gave them in rules.source.
    #[serde(default)]
    set: Set,
    /// Start from this saved revision (e.g. "R1") before `set` is applied.
    #[serde(default)]
    from_revision: Option<String>,
    /// Compare the draft with this saved revision from now on.
    #[serde(default)]
    baseline: Option<String>,
    /// A note kept with the next revision, at most 600 characters.
    #[serde(default)]
    note: Option<String>,
    /// A few words for the list of changes, in the user's language: what this edit is for.
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The project's id or exact name.
    project: String,
    /// The version you last read.
    version: u64,
    /// Go forward again instead of back.
    #[serde(default)]
    redo: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Which {
    /// The project's id or exact name.
    project: String,
    /// A saved revision such as "R2". Without it, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// Figures to try in place of the plate's own, by path. Nothing is saved.
    #[serde(default)]
    set: Set,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Compare {
    /// The project's id or exact name.
    project: String,
    /// The older revision, such as "R1".
    from: String,
    /// The newer revision. Without it, the draft.
    #[serde(default)]
    to: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    /// The project's id or exact name.
    project: String,
    /// Try B turned by a quarter turn, only if the user allows it. Without it, as the draft's
    /// lock says. Nothing is saved.
    #[serde(default)]
    may_turn_b: Option<bool>,
    /// Try a larger plate, only if the user allows it. Without it, as the draft's lock says.
    /// Nothing is saved.
    #[serde(default)]
    may_resize_plate: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveRevision {
    /// The project's id or exact name.
    project: String,
    /// The version you last read.
    version: u64,
    /// The revision's name, not used before in this project.
    name: String,
    /// The draft's contentHash as you last read it, to be sure that what is saved is what you
    /// reviewed.
    content_hash: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Export {
    /// The project's id or exact name.
    project: String,
    /// The version you last read.
    version: u64,
    /// The saved revision to pack, such as "R2".
    revision: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    /// The project's id or exact name.
    project: String,
    /// A saved revision such as "R2". Without it, the draft.
    #[serde(default)]
    revision: Option<String>,
    /// Figures to try in place of the plate's own, by path. Nothing is saved.
    #[serde(default)]
    set: Set,
    /// One picture for each: front, back, left, right, top, bottom, iso, iso_back, iso_below.
    /// Without any, one sheet with top, front, right and iso.
    #[serde(default)]
    views: Vec<ViewName>,
    /// Cut the plate across an axis and look at the cut face.
    #[serde(default)]
    section: Option<Section>,
    /// Pixels across, 240 to 2000; 1000 without it.
    #[serde(default)]
    width: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewName {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    Iso,
    IsoBack,
    IsoBelow,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// The axis the cutting plane is square to.
    pub axis: AxisName,
    /// Where the plane crosses that axis, mm.
    pub at: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AxisName {
    X,
    Y,
    Z,
}

/// The id of the project called `text`, or `text` itself where it is an id.
fn id_of(link: &Link, text: &str) -> Result<String, Trouble> {
    let hex = |h: &str| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit());
    if text.strip_prefix("p-").is_some_and(hex) {
        return Ok(text.into());
    }
    let list = link.get("/api/projects")?;
    let all = list["projects"].as_array().cloned().unwrap_or_default();
    let found = all.iter().find(|p| p["name"] == text);
    match found.and_then(|p| p["id"].as_str()) {
        Some(id) => Ok(id.into()),
        None => Err(Trouble::Refused(
            404,
            json!({ "code": "notFound", "message": format!("There is no project with the id or name “{text}”.") }),
        )),
    }
}

/// The fields of `v` called `names`, those it has.
fn only(v: &Value, names: &[&str]) -> Value {
    let kept: Map<String, Value> = names
        .iter()
        .filter_map(|n| Some((n.to_string(), v.get(n)?.clone())))
        .collect();
    Value::Object(kept)
}

/// The last `n` of a list, each as `each` says it.
fn last(v: &Value, n: usize, each: impl Fn(&Value) -> Value) -> Vec<Value> {
    let all = v.as_array().map(Vec::as_slice).unwrap_or_default();
    all[all.len().saturating_sub(n)..]
        .iter()
        .map(each)
        .collect()
}

/// A review, without what only the drawing needs.
fn review(e: &Value) -> Value {
    let findings = last(&e["findings"], usize::MAX, |f| {
        only(
            f,
            &[
                "code",
                "severity",
                "title",
                "message",
                "holes",
                "edge",
                "value",
                "limit",
                "shortfall",
                "source",
                "affects",
            ],
        )
    });
    let least = |k: &str| only(&e[k], &["value", "limit", "holes", "edge"]);
    let mut out = json!({
        "passes": e["inputOk"] == true && e["shapeOk"] == true && e["rulesOk"] == true,
        "inputOk": e["inputOk"],
        "shapeOk": e["shapeOk"],
        "rulesOk": e["rulesOk"],
        "contentHash": e["contentHash"],
        "headline": e["headline"],
        "findings": findings,
        "tightestBetweenHoles": least("tightestHole"),
        "tightestToEdge": least("tightestEdge"),
        "expectedVolumeMm3": e["expectedVolume"],
        "holes": e["holes"],
    });
    if !e["plateHint"].is_null() {
        out["plateHint"] = e["plateHint"].clone();
    }
    if !e["diff"].is_null() {
        out["comparison"] = difference(&e["diff"]);
    }
    out
}

fn difference(d: &Value) -> Value {
    json!({
        "with": d["base"],
        "changedFigures": d["params"],
        "movedHoles": last(&d["moves"], usize::MAX, |m| {
            only(m, &["id", "from", "to", "dx", "dy", "distance", "dFrom", "dTo"])
        }),
        "sameLayout": d["sameLayout"],
    })
}

/// A project, without the figures of every step back.
fn project(p: &Value) -> Value {
    let inner = &p["project"];
    let states = &p["revisionStates"];
    let revisions = last(&inner["revisions"], usize::MAX, |r| {
        let mut one = only(
            r,
            &[
                "id",
                "name",
                "createdAt",
                "parent",
                "baseline",
                "note",
                "contentHash",
            ],
        );
        let state = states
            .as_array()
            .and_then(|all| all.iter().find(|s| s["id"] == r["id"]));
        if let Some(s) = state {
            one["passes"] = s["passes"].clone();
        }
        one
    });
    let labels = |k: &str| last(&p["history"][k], 10, |s| s["label"].clone());
    let mut out = json!({
        "project": p["id"],
        "name": inner["name"],
        "version": p["version"],
        "savedAt": p["savedAt"],
        "draft": inner["draft"],
        "revisions": revisions,
        "undo": labels("undo"),
        "redo": labels("redo"),
        "recentChanges": last(&p["log"], 10, Value::clone),
        "exports": last(&inner["exports"], 5, |x| only(x, &["revision", "exportedAt", "fileName", "packageSha256"])),
    });
    if !p["evaluation"].is_null() {
        out["evaluation"] = review(&p["evaluation"]);
    }
    out
}

/// The plain values of `v` by their paths.
fn leaves(v: &Value, at: &str, out: &mut Set) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                let dot = if at.is_empty() { "" } else { "." };
                leaves(v, &format!("{at}{dot}{k}"), out);
            }
        }
        _ => {
            out.insert(at.into(), v.clone());
        }
    }
}

/// What to set in `from` to have `to`.
fn between(from: &Value, to: &Value) -> Set {
    let (mut a, mut b) = (Set::new(), Set::new());
    leaves(from, "", &mut a);
    leaves(to, "", &mut b);
    b.retain(|k, v| a.get(k) != Some(v));
    b
}

/// The plate a question is about, reviewed.
fn evaluated(link: &Link, w: &Which) -> Result<Value, Trouble> {
    let id = id_of(link, &w.project)?;
    link.post(
        &format!("/api/projects/{id}/evaluate"),
        &json!({ "revision": w.revision, "set": w.set }),
    )
}

/// The solid of `spec`, built and proved by the kernel, without its mesh.
fn built(link: &Link, spec: &Value) -> Result<Value, Trouble> {
    // A lane of its own: two builds asked for together are both wanted.
    let lane = format!(
        "mcp-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let mut b = link.post(
        "/api/build",
        &json!({ "requestId": 0, "lane": lane, "spec": spec }),
    )?;
    if let Some(b) = b.as_object_mut() {
        b.remove("glb");
        b.remove("requestId");
    }
    Ok(b)
}

#[tool_router(router = plate_tools, vis = "pub")]
impl Cad {
    #[tool(
        description = "List the plate projects on this machine, newest first, with their versions and whether each draft meets its rules.",
        annotations(
            title = "List plate projects",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_list_projects(
        &self,
        Parameters(List {}): Parameters<List>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, |link| Ok(link.get("/api/projects")?.into()))
            .await
    }

    #[tool(
        description = "Open a plate project: its draft with every figure, its review, its saved revisions, the steps that can be undone and who changed it last. Gives the version that every change needs.",
        annotations(
            title = "Open a plate project",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_open_project(
        &self,
        Parameters(p): Parameters<Open>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let stored = link.get(&format!("/api/projects/{id}"))?;
            let e = link.post(&format!("/api/projects/{id}/evaluate"), &json!({}))?;
            let mut out = project(&stored);
            out["evaluation"] = review(&e["evaluation"]);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Start a new project for an adapter plate: a rectangle centred on the origin with two patterns, A and B, of four round through holes each. For any other shape use the model_ tools.",
        annotations(
            title = "Create a plate project",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn plate_create_project(
        &self,
        Parameters(p): Parameters<Create>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let by = by(&ctx);
        self.ask(&ctx, move |link| {
            let made = link.post(
                "/api/projects",
                &json!({ "kind": "blank", "name": p.name, "set": p.set, "by": by }),
            )?;
            Ok(project(&made).into())
        })
        .await
    }

    #[tool(
        description = "Change figures of a project's draft by name, or go on from a saved revision. Needs the version you last read; if the user or another agent has changed the project since, it is refused with `conflict` and nothing is written. The old figures stay one undo away. Answers with the new version and the review of the new draft.",
        annotations(
            title = "Edit a plate draft",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn plate_edit_draft(
        &self,
        Parameters(p): Parameters<Edit>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let by = by(&ctx);
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let done = link.post(
                &format!("/api/projects/{id}/edit"),
                &json!({
                    "version": p.version,
                    "set": p.set,
                    "from": p.from_revision,
                    "baseline": p.baseline,
                    "note": p.note,
                    "label": p.label,
                    "by": by,
                }),
            )?;
            Ok(project(&done).into())
        })
        .await
    }

    #[tool(
        description = "Take back the last step of a project's draft, or with redo go forward again. The step may be the user's: undo your own unless asked. Saved revisions are never touched.",
        annotations(
            title = "Undo or redo on a plate draft",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn plate_undo(
        &self,
        Parameters(p): Parameters<Step>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let by = by(&ctx);
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let done = link.post(
                &format!("/api/projects/{id}/step"),
                &json!({ "version": p.version, "forward": p.redo, "by": by }),
            )?;
            Ok(project(&done).into())
        })
        .await
    }

    #[tool(
        description = "Review a draft or a saved revision against the distances entered: what fails, between which holes or edges, by how much, and where the limit comes from. With `set`, a what-if that saves nothing.",
        annotations(
            title = "Evaluate a plate",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_evaluate(
        &self,
        Parameters(w): Parameters<Which>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let e = evaluated(link, &w)?;
            let mut out = only(&e, &["id", "version", "of", "tried", "spec", "locks"]);
            out["evaluation"] = review(&e["evaluation"]);
            Ok(out.into())
        })
        .await
    }

    #[tool(
        description = "Build the solid of a draft or revision with the kernel, check it, write it as STEP, read that STEP back and check it again. Says whether both agree with the figures, how far off they are, and how long it took. Nothing is saved.",
        annotations(
            title = "Build a plate's solid",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_build(
        &self,
        Parameters(w): Parameters<Which>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let e = evaluated(link, &w)?;
            let b = built(link, &e["spec"])?;
            Ok(json!({
                "of": e["of"],
                "version": e["version"],
                "contentHash": b["contentHash"],
                "valid": true,
                "meetsRules": review(&e["evaluation"])["passes"],
                "solid": {
                    "solids": b["solid"]["measured"]["solids"],
                    "faces": b["solid"]["measured"]["faces"],
                    "throughHoles": b["solid"]["measured"]["throughHoles"],
                    "volumeMm3": b["solid"]["measured"]["volume"],
                },
                "largestDeviationMm": b["solid"]["deviation"],
                "stepReadBack": {
                    "bytes": b["stepBytes"],
                    "volumeMm3": b["readBack"]["measured"]["volume"],
                    "largestDeviationMm": b["readBack"]["deviation"],
                },
                "timingsMs": b["timings"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Measure the built solid of a draft or revision: overall box, volume, and for every hole its axis, diameter and depth as found on the solid's own cylinders, beside the least material between holes and to the edges.",
        annotations(
            title = "Measure a plate",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_measure(
        &self,
        Parameters(w): Parameters<Which>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let e = evaluated(link, &w)?;
            let b = built(link, &e["spec"])?;
            let m = &b["solid"]["measured"];
            let r = review(&e["evaluation"]);
            Ok(json!({
                "of": e["of"],
                "version": e["version"],
                "contentHash": b["contentHash"],
                "boxMinMm": m["bboxMin"],
                "boxMaxMm": m["bboxMax"],
                "volumeMm3": m["volume"],
                "holes": m["holes"],
                "tightestBetweenHoles": r["tightestBetweenHoles"],
                "tightestToEdge": r["tightestToEdge"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Compare two saved revisions, or a revision with the draft: which figures changed, where each hole moved, and how the review differs.",
        annotations(
            title = "Compare plate revisions",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_compare_revisions(
        &self,
        Parameters(p): Parameters<Compare>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let path = format!("/api/projects/{id}/evaluate");
            let old = link.post(&path, &json!({ "revision": p.from }))?;
            let new = link.post(&path, &json!({ "revision": p.to, "baseline": p.from }))?;
            let side = |e: &Value| {
                let r = review(&e["evaluation"]);
                let mut s = only(
                    &r,
                    &[
                        "passes",
                        "contentHash",
                        "tightestBetweenHoles",
                        "tightestToEdge",
                        "expectedVolumeMm3",
                    ],
                );
                s["of"] = e["of"].clone();
                s["failing"] = last(&r["findings"], usize::MAX, |f| {
                    only(f, &["code", "severity", "message"])
                })
                .into_iter()
                .filter(|f| {
                    ["input", "geometry", "rule"]
                        .iter()
                        .any(|k| f["severity"] == *k)
                })
                .collect();
                s
            };
            Ok(json!({
                "from": side(&old),
                "to": side(&new),
                "changes": difference(&new["evaluation"]["diff"]),
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Search for plates that meet the rules, changing only what the user permits: turning B by a quarter turn, or a larger plate. A short finite list, each reviewed whole; the rules and hole patterns are never touched. Each option comes with the `set` to give plate_edit_draft. Nothing is saved. Ask the user before applying one: turning B or resizing the stock is their decision.",
        annotations(
            title = "Search permitted alternatives",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_search_alternatives(
        &self,
        Parameters(p): Parameters<Search>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let mut set = Set::new();
            for (path, may) in [
                ("locks.bRotation", p.may_turn_b),
                ("locks.plateSize", p.may_resize_plate),
            ] {
                if let Some(may) = may {
                    set.insert(path.into(), json!(!may));
                }
            }
            let e = link.post(
                &format!("/api/projects/{id}/evaluate"),
                &json!({ "set": set }),
            )?;
            let found = &e["evaluation"]["search"];
            if found.is_null() {
                return Ok(json!({
                    "version": e["version"],
                    "searched": false,
                    "reason": "The draft already meets its rules, or its figures cannot be used yet. See plate_evaluate.",
                    "evaluation": review(&e["evaluation"]),
                })
                .into());
            }
            let options = last(&found["options"], usize::MAX, |o| {
                let mut one = only(o, &["id", "label", "changes", "tightest", "surplus", "unchecked", "contentHash"]);
                one["set"] = json!(between(&e["spec"], &o["spec"]));
                one
            });
            Ok(json!({
                "version": e["version"],
                "searched": true,
                "locks": e["locks"],
                "tried": found["tried"],
                "options": options,
                "rejected": found["rejected"],
                "explanation": found["explanation"],
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "Freeze the draft as the project's next revision, which nothing can change afterwards. Needs the version and the contentHash you last read, so that only what was reviewed is saved. A draft that breaks rules can be saved and stays marked as failing.",
        annotations(
            title = "Save an immutable plate revision",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn plate_save_revision(
        &self,
        Parameters(p): Parameters<SaveRevision>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let by = by(&ctx);
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let done = link.post(
                &format!("/api/projects/{id}/revisions"),
                &json!({
                    "version": p.version,
                    "name": p.name,
                    "contentHash": p.content_hash,
                    "by": by,
                }),
            )?;
            Ok(project(&done).into())
        })
        .await
    }

    #[tool(
        description = "Pack a saved revision that meets its rules as a ZIP for the shop to review: STEP, drawing, hole table, manifest with checksums, project file. The solid is built, checked, written and read back on the way, then the package on disk is opened and checked again. It goes into the `exports` folder of the data folder, never over another file. A review package, not a certificate: pass on what notChecked lists.",
        annotations(
            title = "Export a verified review package",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn plate_export_package(
        &self,
        Parameters(p): Parameters<Export>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        let by = by(&ctx);
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let stored = link.get(&format!("/api/projects/{id}"))?;
            let all = stored["project"]["revisions"].as_array();
            let r = all.and_then(|all| all.iter().find(|r| r["id"] == p.revision.as_str()));
            let hash = r.map_or(Value::Null, |r| r["contentHash"].clone());
            if hash.is_null() {
                return Err(Trouble::Refused(
                    404,
                    json!({ "code": "notFound", "message": format!("The project has no revision {}.", p.revision) }),
                ));
            }
            let zip = link.ask(
                "POST",
                &format!("/api/projects/{id}/export"),
                Some(&json!({
                    "version": p.version,
                    "revision": p.revision,
                    "contentHash": hash,
                    "by": by,
                })),
            )?;
            let name = zip
                .header("Content-Disposition")
                .and_then(|d| d.split_once("filename=\"")?.1.strip_suffix('"'))
                .unwrap_or_default();
            let path = exports::put(link.dir(), name, &zip.body)?;
            // What was written, not what was meant to be.
            let on_disk = std::fs::read(&path)
                .map_err(|e| Trouble::Unsure(format!("{} cannot be read back: {e}", path.display())))?;
            let opened = verify(&on_disk, &Ctx::new()).map_err(|why| {
                Trouble::Refused(
                    500,
                    json!({ "code": "altered", "message": format!("The package on disk fails its own check: {}", why.join(" ")) }),
                )
            })?;
            let version = zip
                .header("X-Project-Version")
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0);
            Ok(json!({
                "file": path.display().to_string(),
                "bytes": on_disk.len(),
                "verified": true,
                "manifest": opened.manifest,
                "version": version.unwrap_or(p.version),
                "recordedInProject": version.is_some(),
            })
            .into())
        })
        .await
    }

    #[tool(
        description = "See the plate: pictures of the solid the kernel builds for a draft, a saved revision or a what-if. Without views, one sheet with top, front, right and iso to one scale, overall lengths in mm. Use it to check your own work after every change.",
        annotations(
            title = "Preview a plate",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn plate_preview(
        &self,
        Parameters(p): Parameters<Preview>,
        ctx: RequestContext<RoleServer>,
    ) -> Answer {
        self.ask(&ctx, move |link| {
            let id = id_of(link, &p.project)?;
            let width = p.width.unwrap_or(1000);
            let shown = link.post(
                &format!("/api/projects/{id}/preview"),
                &json!({
                    "revision": p.revision,
                    "set": p.set,
                    "views": p.views,
                    "cut": p.section,
                    "width": width,
                    "height": (width * 3 / 4).max(240),
                }),
            )?;
            Ok(Told::with_pictures(shown))
        })
        .await
    }
}
