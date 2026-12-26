//! The page where a person says yes to the figures of a plate, `approve.html`, and what it asks.
//! The page of declared models, `model.html`, asks for a yes the same way.
//!
//! Every other address answers any program of this machine. These answer only the workbench's own
//! page as a browser shows it: the request names the workbench as its origin. The first sheet the
//! page asks for gives the browser a session, in a cookie no script can read, and a yes needs that
//! session and a ticket, good once, for exactly what the page showed. Whether that still stands is
//! looked at again under the lock of the write. A change typed on the page of declared models is
//! known as typed there by the same origin and session, see [`crate::sources`].
//!
//! That tells a page from a tool. It does not tell a person from a program that drives the browser
//! or sends what a browser would, whichever account of this machine it runs as: the workbench
//! listens to the whole machine, and a browser has nothing to show that another program could not.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, PoisonError};

use parametric::sweep::Seen;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::approval::Of;
use crate::clock;
use crate::diff::changed_inputs;
use crate::evaluate::{input_findings, review};
use crate::http::Head;
use crate::key::Key;
use crate::model::content_hash;
use crate::origins::figures;
use crate::server::{Answered, App, Refusal, Reply, parse, refuse};
use crate::source::{Drawings, MAX_IMAGE, Source, from_base64};
use crate::store::{Act, PAGE, StoreError, Stored};

/// How many sessions, and how many tickets, are remembered at once. The oldest go first.
const KEPT: usize = 64;

/// What the headers of a request say of who sent it.
pub struct Visit {
    /// Whether a browser says that a page of this workbench sent it.
    own_page: bool,
    /// What it carries under the name of our cookie, whether or not it is one of ours. A page of
    /// another port may have set one beside it, and the browser sends both.
    sessions: Vec<String>,
    port: u16,
}

/// The name of the cookie. A browser gives a cookie to every port of a machine, so the name says
/// whose it is.
fn cookie(port: u16) -> String {
    format!("approve-{port}")
}

impl Visit {
    /// Of a request to the workbench at `port`.
    pub fn of(r: &Head, port: u16) -> Visit {
        let host = r.header("Host").unwrap_or_default();
        let origin = r.header("Origin").and_then(|o| o.strip_prefix("http://"));
        let site = r.header("Sec-Fetch-Site");
        let cookies = r.header("Cookie").unwrap_or_default().split(';');
        let ours = cookies.filter_map(|c| c.trim().split_once('='));
        let name = cookie(port);
        Visit {
            own_page: origin == Some(host) && site.is_none_or(|s| s == "same-origin"),
            sessions: ours.filter(|c| c.0 == name).map(|c| c.1.into()).collect(),
            port,
        }
    }
}

/// Leave to approve one thing as one page showed it.
pub(crate) struct Ticket {
    code: Key,
    session: String,
    pub(crate) project: String,
    pub(crate) revision: Option<String>,
    pub(crate) version: u64,
    pub(crate) content_hash: String,
    pub(crate) design_version: u64,
    /// Of a plate. A declared model has none.
    source: Source,
    /// Of a declared model that moves: what the page showed of its way.
    pub(crate) path: Option<Seen>,
    /// Of a declared model: the code of what the page showed of who gave its figures.
    pub(crate) sources: Option<String>,
}

/// What a page shows and may be approved, before it has a ticket.
pub(crate) struct Shown {
    pub(crate) project: String,
    pub(crate) revision: Option<String>,
    pub(crate) version: u64,
    pub(crate) content_hash: String,
    pub(crate) design_version: u64,
    pub(crate) source: Source,
    pub(crate) path: Option<Seen>,
    pub(crate) sources: Option<String>,
}

/// The sessions of the pages and the tickets they hold. None outlives the program.
#[derive(Default)]
pub struct Desk {
    sessions: Mutex<VecDeque<Key>>,
    tickets: Mutex<VecDeque<Ticket>>,
}

/// Puts `new` last in `all`, and lets the oldest go.
fn keep<T>(all: &Mutex<VecDeque<T>>, new: T) {
    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
    all.push_back(new);
    while all.len() > KEPT {
        all.pop_front();
    }
}

impl Desk {
    fn knows(&self, session: &str) -> bool {
        let all = self.sessions.lock();
        let all = all.unwrap_or_else(PoisonError::into_inner);
        all.iter().any(|k| k.is(session))
    }

    /// The ticket `code` given to `session` for project `id`, which is not good again.
    fn take(&self, code: &str, session: &str, id: &str) -> Option<Ticket> {
        let mut all = self.tickets.lock().unwrap_or_else(PoisonError::into_inner);
        let ours = |t: &Ticket| t.code.is(code) && t.session == session && t.project == id;
        let at = all.iter().position(ours)?;
        all.remove(at)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SheetBody {
    /// A revision by its id, or nothing of the draft.
    revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApproveBody {
    ticket: String,
    /// Each figure nobody was known to have given, with the value the person saw.
    #[serde(default)]
    confirmed: BTreeMap<String, f64>,
    /// There is no drawing: the figures were entered by hand.
    #[serde(default)]
    manual: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SourceBody {
    version: u64,
    /// The picture of the drawing, in base64.
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    manual: bool,
    #[serde(default)]
    none: bool,
}

fn not_the_page() -> Refusal {
    refuse(
        403,
        "notThePage",
        "Chỉ duyệt được trên trang duyệt mở trong trình duyệt. Tải lại trang rồi thử lại.",
    )
}

/// A source that says there is no drawing, under an id of its own.
fn by_hand() -> Result<Source, StoreError> {
    let id = format!("manual-{}", &Key::new()?.show()[..8]);
    Ok(Source::Manual { id })
}

impl App {
    /// The session of the page that sent a request, or a refusal of anything else.
    pub(crate) fn sitting(&self, visit: &Visit) -> Result<String, Refusal> {
        let ours = visit.sessions.iter().find(|s| self.desk.knows(s));
        let ours = ours.filter(|_| visit.own_page);
        ours.cloned().ok_or_else(not_the_page)
    }

    /// The same, where a browser that brings no session of this run gets one: `reply` takes it
    /// there, and the browser keeps it for each page it opens after.
    pub(crate) fn seated(&self, visit: &Visit, reply: &mut Reply) -> Result<String, Refusal> {
        self.page_only(visit)?;
        if let Ok(s) = self.sitting(visit) {
            return Ok(s);
        }
        let new = Key::new().map_err(StoreError::Io)?;
        let code = new.show().to_string();
        let given = format!(
            "{}={code}; Path=/api/; HttpOnly; SameSite=Strict",
            cookie(visit.port)
        );
        reply.headers.push(("Set-Cookie", given));
        keep(&self.desk.sessions, new);
        Ok(code)
    }

    /// Refuses whatever is not a page of this workbench.
    pub(crate) fn page_only(&self, visit: &Visit) -> Result<(), Refusal> {
        if visit.own_page {
            Ok(())
        } else {
            Err(not_the_page())
        }
    }

    /// The sheet `v` with a ticket for `what` it shows, for the session of the page that asks.
    pub(crate) fn ticketed(&self, mut v: Value, what: Shown, visit: &Visit) -> Answered {
        self.page_only(visit)?;
        let ticket = Key::new().map_err(StoreError::Io)?;
        v["ticket"] = json!(ticket.show());
        let mut reply = Reply::json(200, &v);
        let session = self.seated(visit, &mut reply)?;
        let ticket = Ticket {
            code: ticket,
            session,
            project: what.project,
            revision: what.revision,
            version: what.version,
            content_hash: what.content_hash,
            design_version: what.design_version,
            source: what.source,
            path: what.path,
            sources: what.sources,
        };
        keep(&self.desk.tickets, ticket);
        Ok(reply)
    }

    /// What the ticket `code` of the page behind `visit` is for, in project `id`. It is spent.
    pub(crate) fn ticket(&self, code: &str, id: &str, visit: &Visit) -> Result<Ticket, Refusal> {
        let session = self.sitting(visit)?;
        self.desk.take(code, &session, id).ok_or_else(|| {
            refuse(
                409,
                "ticketSpent",
                "Trang này đã cũ. Xem lại nội dung rồi duyệt.",
            )
        })
    }

    /// What the page shows of a draft or a revision, with a ticket for exactly that.
    pub(crate) fn approval_sheet(&self, id: &str, body: &[u8], visit: &Visit) -> Answered {
        self.page_only(visit)?;
        let b: SheetBody = parse(body)?;
        let s = self.store.load(id)?;
        let of: Of = b.revision.as_deref();
        let revision = of
            .map(|r| {
                let none = || refuse(404, "notFound", format!("Không có mốc {r}."));
                s.project.revision(r).ok_or_else(none)
            })
            .transpose()?;
        let spec = revision.map_or(&s.project.draft.spec, |r| &r.spec);
        let before = match revision {
            Some(r) => r.parent.as_deref(),
            None => s.project.draft.parent.as_deref(),
        };
        let before = before.and_then(|p| s.project.revision(p));
        let e = review(spec);
        let mut v = json!({
            "project": s.id,
            "name": s.project.name,
            "version": s.version,
            "revision": revision.map(|r| json!({ "id": r.id, "name": r.name })),
            "spec": spec,
            "source": s.trail.source,
            "since": before.map(|b| json!({
                "id": b.id,
                "name": b.name,
                "figures": figures(&b.spec),
                "changes": changed_inputs(&b.spec, spec),
            })),
            "review": {
                "passes": e.passes(),
                "inputOk": e.input_ok,
                "faults": e.blocking().map(|f| json!({ "title": f.title, "message": f.message }))
                    .collect::<Vec<_>>(),
            },
            "revisions": s.project.revisions.iter().map(|r| json!({
                "id": r.id,
                "name": r.name,
                "state": self.store.approvals.standing(&s, Some(&r.id)).state,
            })).collect::<Vec<_>>(),
        });
        let told = self.store.approvals.told_whole(&s, of);
        if let (Value::Object(v), Value::Object(told)) = (&mut v, told) {
            v.extend(told);
        }
        let what = Shown {
            project: s.id.clone(),
            revision: b.revision.clone(),
            version: s.version,
            content_hash: content_hash(spec),
            design_version: s.trail.design_version,
            source: s.trail.source.clone(),
            path: None,
            sources: None,
        };
        self.ticketed(v, what, visit)
    }

    /// A person's yes to what a ticket is for.
    pub(crate) fn approve(&self, id: &str, body: &[u8], visit: &Visit) -> Answered {
        self.sitting(visit)?;
        let b: ApproveBody = parse(body)?;
        let t = self.ticket(&b.ticket, id, visit)?;
        let of: Of = t.revision.as_deref();
        let what = match of {
            None => "Duyệt số liệu của bản nháp".to_string(),
            Some(r) => format!("Duyệt số liệu của mốc {r}"),
        };
        let act = Act::new(PAGE, what);
        let s = self.store.change(id, t.version, &act, |s| {
            let spec = match of {
                None => &s.project.draft.spec,
                Some(r) => &s.project.revision(r).ok_or(StoreError::NotFound)?.spec,
            };
            let now = (content_hash(spec), s.trail.design_version, &s.trail.source);
            if now != (t.content_hash, t.design_version, &t.source) {
                return Err(StoreError::Conflict {
                    current: s.version,
                    last: s.log.last().cloned(),
                });
            }
            if let Some(f) = input_findings(spec).first() {
                return Err(f.message.clone().into());
            }
            if b.manual && s.trail.source == Source::None {
                s.trail.source = by_hand()?;
                // This very write is the one that says so.
                s.trail.design_version = s.version + 1;
            }
            let approvals = &self.store.approvals;
            approvals.approve(s, of, &b.confirmed, &clock::now())
        })?;
        Ok(Reply::json(200, &self.shown(&s)))
    }

    /// Links a project to what its figures are checked against.
    pub(crate) fn link_source(&self, id: &str, body: &[u8]) -> Answered {
        let b: SourceBody = parse(body)?;
        let s: Stored = self.store.load(id)?;
        let had = &s.trail.source;
        let (source, picture) = match (b.image, b.manual, b.none) {
            (Some(text), false, false) => {
                let too_large = || refuse(413, "tooLarge", "Ảnh lớn quá 11 MB.");
                if text.len() > MAX_IMAGE.div_ceil(3) * 4 {
                    return Err(too_large());
                }
                let bad = |why| refuse(422, "badImage", why);
                let bytes = from_base64(&text).ok_or_else(|| bad("Ảnh gửi lên không đọc được."))?;
                if bytes.len() > MAX_IMAGE {
                    return Err(too_large());
                }
                (Drawings::read(&bytes).map_err(bad)?, Some(bytes))
            }
            (None, true, false) => match had {
                Source::Manual { .. } => (had.clone(), None),
                _ => (by_hand()?, None),
            },
            (None, false, true) => (Source::None, None),
            _ => {
                return Err(refuse(
                    400,
                    "badRequest",
                    "Chọn đúng một: ảnh, nhập tay, hoặc không có nguồn.",
                ));
            }
        };
        if source != *had {
            // Refused by the change below as well, but by then the picture would be on the disk.
            self.store.seen(id, b.version)?;
        }
        if let (Source::Drawing { sha256, .. }, Some(bytes)) = (&source, picture) {
            self.store.drawings.keep(sha256, &bytes)?;
        }
        if source == *had {
            return Ok(Reply::json(200, &self.shown(&s)));
        }
        let act = Act::new(PAGE, format!("Nguồn đối chiếu: {}", source.words()));
        let s = self.store.change(id, b.version, &act, |s| {
            s.trail.source = source;
            Ok(())
        })?;
        Ok(Reply::json(200, &self.shown(&s)))
    }

    /// The picture of a drawing.
    pub(crate) fn image(&self, sha256: &str) -> Answered {
        let found = self.store.drawings.get(sha256);
        let kind = |b: &[u8]| match Drawings::read(b) {
            Ok(Source::Drawing { media_type, .. }) => Some(media_type),
            _ => None,
        };
        let bytes = found
            .ok_or_else(|| refuse(404, "notFound", "Không còn ảnh này trong thư mục dữ liệu."))?;
        Ok(Reply {
            status: 200,
            kind: kind(&bytes).unwrap_or_else(|| "application/octet-stream".into()),
            body: bytes,
            headers: Vec::new(),
        })
    }
}
